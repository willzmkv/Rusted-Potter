//! Pure vertex-blending, camera-fit, draw-matching, cut-detection and grid-clock logic for frames above 60 Hz.

use std::collections::HashMap;
use std::hash::Hash;

/// For numbers of the game's own, which nobody picks to collide: the standard hasher took a fifth of a frame.
#[derive(Default)]
pub(crate) struct QuickHasher(u64);

impl std::hash::Hasher for QuickHasher {
    fn write(&mut self, bytes: &[u8]) {
        let mut words = bytes.chunks_exact(8);
        words.by_ref().for_each(|w| self.write_u64(u64::from_le_bytes(w.try_into().unwrap())));
        let rest = words.remainder();
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.write_u64(u64::from_le_bytes(last));
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(n as u64);
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(23) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}

pub(crate) type Quick = std::hash::BuildHasherDefault<QuickHasher>;

/// Duration of one game step: 60000/1001 Hz.
pub const STEP_PERIOD: f64 = 1001.0 / 60000.0;

fn eff_w(w: f32) -> f32 {
    if w != 0.0 { w } else { 1.0 }
}

pub fn is_2d(pos: [f32; 4]) -> bool {
    (eff_w(pos[3]) - 1.0).abs() < 1e-4
}

pub fn draw_is_2d(positions: &[[f32; 4]]) -> bool {
    !positions.is_empty() && positions.iter().all(|&p| is_2d(p))
}

fn on_screen(p: [f32; 4], width: f32) -> bool {
    eff_w(p[3]) > 0.0 && (0.0..=width).contains(&p[0]) && (0.0..=width).contains(&p[1])
}

/// Blends two screen-space vertices (x, y, z, w). 2D vertices lerp directly with `w = 1`;
/// 3D vertices lerp linearly in homogeneous space `h = (x*w, y*w, z*w, w)` regardless of the sign of either `w`.
pub fn blend(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    if !a.iter().chain(&b).all(|x| x.is_finite()) || !t.is_finite() {
        return b;
    }
    let wa = eff_w(a[3]);
    let wb = eff_w(b[3]);
    if (wa - 1.0).abs() < 1e-4 && (wb - 1.0).abs() < 1e-4 {
        let u = 1.0 - t;
        let out = [a[0] * u + b[0] * t, a[1] * u + b[1] * t, a[2] * u + b[2] * t, 1.0];
        return if out.iter().all(|x| x.is_finite()) { out } else { b };
    }
    let tf = t as f64;
    let uf = 1.0 - tf;
    let (wa, wb) = (wa as f64, wb as f64);
    let w = wa * uf + wb * tf;
    if !w.is_finite() || w.abs() < 1e-6 {
        return b;
    }
    let out = [
        ((a[0] as f64 * wa * uf + b[0] as f64 * wb * tf) / w) as f32,
        ((a[1] as f64 * wa * uf + b[1] as f64 * wb * tf) / w) as f32,
        ((a[2] as f64 * wa * uf + b[2] as f64 * wb * tf) / w) as f32,
        w as f32,
    ];
    if out.iter().all(|x| x.is_finite()) { out } else { b }
}

/// Hot-loop 2D vertex blend in f32 (caller verified both draws are 2D and lengths match).
pub fn blend_2d_slice(from: &[[f32; 4]], to: &[[f32; 4]], out: &mut [[f32; 4]], t: f32) {
    if !t.is_finite() || t == 1.0 {
        out.copy_from_slice(to);
        return;
    }
    if t == 0.0 {
        out.copy_from_slice(from);
        return;
    }
    let u = 1.0 - t;
    for ((&a, &b), d) in from.iter().zip(to).zip(out) {
        let r = [a[0] * u + b[0] * t, a[1] * u + b[1] * t, a[2] * u + b[2] * t, 1.0];
        *d = if r[0].is_finite() && r[1].is_finite() && r[2].is_finite() { r } else { b };
    }
}

/// Hot-loop 3D homogeneous vertex blend in f32 (caller verified lengths match).
pub fn blend_3d_slice(from: &[[f32; 4]], to: &[[f32; 4]], out: &mut [[f32; 4]], t: f32) {
    if !t.is_finite() || t == 1.0 {
        out.copy_from_slice(to);
        return;
    }
    if t == 0.0 {
        out.copy_from_slice(from);
        return;
    }
    let u = 1.0 - t;
    for ((&a, &b), d) in from.iter().zip(to).zip(out) {
        let wa = if a[3] != 0.0 { a[3] } else { 1.0 };
        let wb = if b[3] != 0.0 { b[3] } else { 1.0 };
        let wau = wa * u;
        let wbt = wb * t;
        let w = wau + wbt;
        if w.is_finite() && w.abs() >= 1e-6 {
            let inv = 1.0 / w;
            let r = [
                (a[0] * wau + b[0] * wbt) * inv,
                (a[1] * wau + b[1] * wbt) * inv,
                (a[2] * wau + b[2] * wbt) * inv,
                w,
            ];
            *d = if r[0].is_finite() && r[1].is_finite() && r[2].is_finite() { r } else { b };
        } else {
            *d = b;
        }
    }
}

/// Hot-loop camera-predicted blend for an unmatched 3D draw. Keeps matrix in f64 to avoid near-1 depth cancellation.
pub fn blend_camera_slice(m: &[[f64; 4]; 4], cur: &[[f32; 4]], out: &mut [[f32; 4]], t: f32) {
    if !t.is_finite() || t == 1.0 {
        out.copy_from_slice(cur);
        return;
    }
    for (&c, d) in cur.iter().zip(out) {
        *d = blend_camera(m, c, t);
    }
}

/// Projects a vertex `p` by camera matrix `M` mapping `(x*w, y*w, 1, w)` to `(x*w, y*w, z*w, w)`.
fn mul_mat_vec(m: &[[f64; 4]; 4], h: [f64; 4]) -> [f64; 4] {
    [
        m[0][0] * h[0] + m[0][1] * h[1] + m[0][2] * h[2] + m[0][3] * h[3],
        m[1][0] * h[0] + m[1][1] * h[1] + m[1][2] * h[2] + m[1][3] * h[3],
        m[2][0] * h[0] + m[2][1] * h[1] + m[2][2] * h[2] + m[2][3] * h[3],
        m[3][0] * h[0] + m[3][1] * h[1] + m[3][2] * h[2] + m[3][3] * h[3],
    ]
}

fn mul_4x4(a: &[[f64; 4]; 4], b: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

/// Uses `1.0` instead of `z*w` for the third coordinate so near-1 f32 depth quantization cannot corrupt camera fits.
fn to_h_in(p: [f32; 4]) -> [f64; 4] {
    let w = eff_w(p[3]) as f64;
    [p[0] as f64 * w, p[1] as f64 * w, 1.0, w]
}

fn to_h_out(p: [f32; 4]) -> [f64; 4] {
    let w = eff_w(p[3]) as f64;
    [p[0] as f64 * w, p[1] as f64 * w, p[2] as f64 * w, w]
}

pub fn project_pos(m: &[[f64; 4]; 4], p: [f32; 4]) -> Option<[f32; 4]> {
    let h = mul_mat_vec(m, to_h_in(p));
    if !h.iter().all(|v| v.is_finite()) || h[3].abs() < 1e-6 {
        return None;
    }
    let out = [(h[0] / h[3]) as f32, (h[1] / h[3]) as f32, (h[2] / h[3]) as f32, h[3] as f32];
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// Blends an unmatched 3D vertex from its camera-predicted previous position `M * (x*w, y*w, 1, w)` to `cur`.
pub fn blend_camera(m: &[[f64; 4]; 4], cur: [f32; 4], t: f32) -> [f32; 4] {
    if !cur.iter().all(|x| x.is_finite()) || !t.is_finite() {
        return cur;
    }
    let hc = to_h_out(cur);
    let hp = mul_mat_vec(m, to_h_in(cur));
    let tf = t as f64;
    let uf = 1.0 - tf;
    let h = [
        hp[0] * uf + hc[0] * tf,
        hp[1] * uf + hc[1] * tf,
        hp[2] * uf + hc[2] * tf,
        hp[3] * uf + hc[3] * tf,
    ];
    if !h.iter().all(|v| v.is_finite()) || h[3].abs() < 1e-6 {
        return cur;
    }
    let out = [(h[0] / h[3]) as f32, (h[1] / h[3]) as f32, (h[2] / h[3]) as f32, h[3] as f32];
    if out.iter().all(|v| v.is_finite()) { out } else { cur }
}

/// Solves `a * x = b` for 4 right-hand sides with partial pivoting.
fn solve_4x4(mut a: [[f64; 4]; 4], mut b: [[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut max_piv = 0.0f64;
    let mut min_piv = f64::INFINITY;
    for col in 0..4 {
        let mut piv_row = col;
        let mut piv_abs = a[col][col].abs();
        for row in col + 1..4 {
            let v = a[row][col].abs();
            if v > piv_abs {
                piv_abs = v;
                piv_row = row;
            }
        }
        if !piv_abs.is_finite() || piv_abs < 1e-18 {
            return None;
        }
        max_piv = max_piv.max(piv_abs);
        min_piv = min_piv.min(piv_abs);
        if piv_row != col {
            a.swap(col, piv_row);
            b.swap(col, piv_row);
        }
        let inv = 1.0 / a[col][col];
        for row in col + 1..4 {
            let f = a[row][col] * inv;
            a[row][col] = 0.0;
            for k in col + 1..4 {
                a[row][k] -= f * a[col][k];
            }
            for k in 0..4 {
                b[row][k] -= f * b[col][k];
            }
        }
    }
    if min_piv / max_piv < 1e-12 {
        return None;
    }
    let mut x = [[0.0f64; 4]; 4];
    for row in (0..4).rev() {
        let inv = 1.0 / a[row][row];
        for k in 0..4 {
            let mut s = b[row][k];
            for c in row + 1..4 {
                s -= a[row][c] * x[c][k];
            }
            x[row][k] = s * inv;
        }
    }
    Some(x)
}

fn median(vals: &mut [f64]) -> f64 {
    let mid = vals.len() / 2;
    vals.select_nth_unstable_by(mid, |a, b| a.total_cmp(b));
    let hi = vals[mid];
    if vals.len() % 2 == 1 {
        hi
    } else {
        let lo = vals[..mid].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        0.5 * (lo + hi)
    }
}

struct Sample {
    prev: [f32; 4],
    cur: [f32; 4],
    prev_n: [f64; 4],
    cur_n: [f64; 4],
    visible: bool,
}

fn fit_from_samples(samples: &[Sample], draw_ranges: &[(usize, usize)], keep: &[bool]) -> Option<[[f64; 4]; 4]> {
    let mut g = [[0.0f64; 4]; 4];
    let mut b = [[0.0f64; 4]; 4];
    let mut count = 0usize;
    for (&(start, end), &ok) in draw_ranges.iter().zip(keep) {
        if !ok {
            continue;
        }
        for s in &samples[start..end] {
            let a = s.cur_n;
            let p = s.prev_n;
            // Equilibrate rows so near, far and behind-camera vertices contribute equally.
            let norm2 = a[0] * a[0] + a[1] * a[1] + a[2] * a[2] + a[3] * a[3];
            if !norm2.is_finite() || norm2 < 1e-18 {
                continue;
            }
            let wt = 1.0 / norm2;
            for r in 0..4 {
                let ar = a[r] * wt;
                for c in 0..4 {
                    g[r][c] += ar * a[c];
                    b[r][c] += ar * p[c];
                }
            }
            count += 1;
        }
    }
    if count < 4 {
        return None;
    }
    let x = solve_4x4(g, b)?;
    // Transpose so h_prev_n = M_n * h_cur_n.
    let mut m_n = [[0.0f64; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            m_n[r][c] = x[c][r];
        }
    }
    Some(m_n)
}

fn unnormalise(m_n: &[[f64; 4]; 4], sx: f64, sz: f64, sw: f64, z_mean: f64) -> [[f64; 4]; 4] {
    let t_in = [
        [sx * sw, 0.0, 0.0, 0.0],
        [0.0, sx * sw, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, sw],
    ];
    let t_out_inv = [
        [1.0 / (sx * sw), 0.0, 0.0, 0.0],
        [0.0, 1.0 / (sx * sw), 0.0, 0.0],
        [0.0, 0.0, 1.0 / (sz * sw), z_mean / sw],
        [0.0, 0.0, 0.0, 1.0 / sw],
    ];
    mul_4x4(&t_out_inv, &mul_4x4(m_n, &t_in))
}

fn sample_err_px(m: &[[f64; 4]; 4], s: &Sample) -> Option<f64> {
    if !s.visible {
        return None;
    }
    let h = mul_mat_vec(m, to_h_in(s.cur));
    if !h.iter().all(|v| v.is_finite()) || h[3] <= 1e-6 {
        return Some(f64::INFINITY);
    }
    let dx = h[0] / h[3] - s.prev[0] as f64;
    let dy = h[1] / h[3] - s.prev[1] as f64;
    let d = dx.hypot(dy);
    Some(if d.is_finite() { d } else { f64::INFINITY })
}

/// Fits the 4x4 homogeneous camera transform `M` such that `h_prev = M * h_cur` from unique 3D pairs.
/// Returns `None` if there are too few pairs, the system is ill-conditioned, or the median screen
/// residual exceeds 1 pixel.
pub fn fit_camera(
    pairs: &[(usize, usize)],
    prev_pos: &[&[[f32; 4]]],
    cur_pos: &[&[[f32; 4]]],
    width: f32,
) -> Option<[[f64; 4]; 4]> {
    if pairs.len() < 4 || !width.is_finite() || width <= 0.0 {
        return None;
    }

    // Spread at most 8 vertices per draw and at most ~2000 samples overall.
    let draw_step = (pairs.len() / 2000).max(1);
    let max_draws = (pairs.len() + draw_step - 1) / draw_step;
    let per_draw = (2000 / max_draws.max(1)).clamp(1, 8);

    let mut raw: Vec<([f32; 4], [f32; 4], bool)> = Vec::with_capacity(max_draws * per_draw);
    let mut draw_ranges: Vec<(usize, usize)> = Vec::with_capacity(max_draws);
    let mut z_sum = 0.0f64;
    let mut z_cnt = 0usize;
    let mut z_max_abs = 0.0f64;

    for &(pi, ci) in pairs.iter().step_by(draw_step) {
        let p = prev_pos[pi];
        let c = cur_pos[ci];
        if p.len() != c.len() || p.is_empty() {
            continue;
        }
        let start = raw.len();
        let take = per_draw.min(p.len());
        for k in 0..take {
            let vi = if take == 1 { 0 } else { k * (p.len() - 1) / (take - 1) };
            let (a, b) = (p[vi], c[vi]);
            if !a.iter().chain(&b).all(|x| x.is_finite()) {
                continue;
            }
            let (wa, wb) = (eff_w(a[3]), eff_w(b[3]));
            if wa.abs() < 1e-4 || wb.abs() < 1e-4 {
                continue;
            }
            let visible = on_screen(a, width) || on_screen(b, width);
            if wa > 0.0 && wb > 0.0 {
                z_sum += a[2] as f64 + b[2] as f64;
                z_cnt += 2;
                z_max_abs = z_max_abs.max((a[2] as f64).abs()).max((b[2] as f64).abs());
            }
            raw.push((a, b, visible));
        }
        if raw.len() > start {
            draw_ranges.push((start, raw.len()));
        }
    }

    if draw_ranges.len() < 4 {
        return None;
    }

    // Scale w by its median magnitude and replace input z*w with 1.0 so near-1 f32 depth quantization cannot spoil M.
    let mut w_abs: Vec<f64> = raw
        .iter()
        .flat_map(|&(a, b, _)| [eff_w(a[3]).abs() as f64, eff_w(b[3]).abs() as f64])
        .filter(|&w| w.is_finite() && w > 1e-4)
        .collect();
    let w_scale = if w_abs.is_empty() { 1.0 } else { median(&mut w_abs).max(1e-4) };
    let sw = 1.0 / w_scale;

    let z_mean = if z_cnt > 0 { z_sum / z_cnt as f64 } else { 0.0 };
    let mut z_span = 0.0f64;
    for &(a, b, _) in &raw {
        if eff_w(a[3]) > 0.0 && eff_w(b[3]) > 0.0 {
            z_span = z_span.max((a[2] as f64 - z_mean).abs()).max((b[2] as f64 - z_mean).abs());
        }
    }
    if z_span < 1e-6 * z_max_abs.max(1.0) {
        z_span = z_max_abs.max(1.0);
    }
    let sx = 1.0 / width as f64;
    let sz = 1.0 / z_span;

    let norm_in = |p: [f32; 4]| {
        let w = eff_w(p[3]) as f64 * sw;
        [p[0] as f64 * sx * w, p[1] as f64 * sx * w, 1.0, w]
    };
    let norm_out = |p: [f32; 4]| {
        let w = eff_w(p[3]) as f64 * sw;
        [p[0] as f64 * sx * w, p[1] as f64 * sx * w, (p[2] as f64 - z_mean) * sz * w, w]
    };
    let samples: Vec<Sample> = raw
        .into_iter()
        .map(|(prev, cur, visible)| Sample { prev, cur, prev_n: norm_out(prev), cur_n: norm_in(cur), visible })
        .collect();

    // Deterministic 4-draw RANSAC seed so up to ~1/3 moving draws cannot spoil the first fit.
    let n_draws = draw_ranges.len();
    let score_step = (n_draws / 256).max(1);
    let mut keep = vec![false; n_draws];
    let mut best_m = None;
    let mut best_score = (0usize, f64::INFINITY);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut next_idx = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as usize) % n_draws
    };
    let mut draw_errs = Vec::with_capacity(n_draws / score_step + 1);
    let mut v_errs = Vec::with_capacity(8);

    // For tiny scenes, pick 2 draws per trial so 1 outlier in 4 draws still leaves all-inlier trials.
    let sub_k = if n_draws < 8 { 2 } else { 4 };
    let mut picked = [0usize; 4];
    for _ in 0..48 {
        let mut ok_pick = true;
        for j in 0..sub_k {
            let mut idx = next_idx();
            for prev_j in 0..j {
                if picked[prev_j] == idx {
                    idx = (idx + 1) % n_draws;
                }
            }
            if picked[..j].contains(&idx) {
                ok_pick = false;
                break;
            }
            picked[j] = idx;
        }
        if !ok_pick {
            continue;
        }
        for &idx in &picked[..sub_k] {
            keep[idx] = true;
        }
        let m_n = fit_from_samples(&samples, &draw_ranges, &keep);
        for &idx in &picked[..sub_k] {
            keep[idx] = false;
        }
        let Some(m_n) = m_n else { continue };
        let m = unnormalise(&m_n, sx, sz, sw, z_mean);
        draw_errs.clear();
        let mut inliers = 0usize;
        for &(start, end) in draw_ranges.iter().step_by(score_step) {
            v_errs.clear();
            for s in &samples[start..end] {
                if let Some(e) = sample_err_px(&m, s) {
                    v_errs.push(e);
                }
            }
            if !v_errs.is_empty() {
                let med = median(&mut v_errs);
                if med <= 2.0 {
                    inliers += 1;
                }
                draw_errs.push(med);
            }
        }
        if !draw_errs.is_empty() {
            let med = median(&mut draw_errs);
            if inliers > best_score.0 || (inliers == best_score.0 && med < best_score.1) {
                best_score = (inliers, med);
                best_m = Some(m);
            }
            // Nearly the whole world agrees: the refits below do the rest.
            if inliers * 10 >= draw_errs.len() * 8 && draw_errs.len() * 2 >= n_draws.div_ceil(score_step) {
                break;
            }
        }
    }

    let mut m = best_m?;

    // Iteratively drop outlier draws and refit; tighten below 1 px so moving NPCs/clothes cannot pull M off rigid world geometry.
    for thresh in [8.0, 4.0, 2.0, 1.0, 0.4, 0.15] {
        let mut kept = 0usize;
        for (i, &(start, end)) in draw_ranges.iter().enumerate() {
            v_errs.clear();
            for s in &samples[start..end] {
                if let Some(e) = sample_err_px(&m, s) {
                    v_errs.push(e);
                }
            }
            let ok = if v_errs.is_empty() { false } else { median(&mut v_errs) <= thresh };
            keep[i] = ok;
            if ok {
                kept += 1;
            }
        }
        if kept < 4 {
            break;
        }
        if let Some(m_n) = fit_from_samples(&samples, &draw_ranges, &keep) {
            m = unnormalise(&m_n, sx, sz, sw, z_mean);
        }
    }

    // Final screen-residual gate over all visible sampled vertices.
    let mut all_errs = Vec::with_capacity(samples.len());
    for s in &samples {
        if let Some(e) = sample_err_px(&m, s) {
            all_errs.push(e);
        }
    }
    if all_errs.len() < 4 || median(&mut all_errs) > 1.0 {
        return None;
    }
    Some(m)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MatchKey<K> {
    pub idx_count: u32,
    pub vert_count: u32,
    pub state: K,
}

#[derive(Clone, Copy, Debug)]
pub struct DrawInfo<K> {
    pub key: MatchKey<K>,
    pub mesh: u64,
    pub first_pos: [f32; 4],
    pub is_2d: bool,
}

fn dist_sq_xy(a: [f32; 2], b: [f32; 2]) -> f64 {
    let dx = a[0] as f64 - b[0] as f64;
    let dy = a[1] as f64 - b[1] as f64;
    let d = dx * dx + dy * dy;
    if d.is_finite() { d } else { f64::INFINITY }
}

/// The furthest that vertices spread over a draw lie from where they are looked for in the last frame: with the
/// camera's motion taken back, and as if they had not moved on screen (what the camera follows). The second is not asked
/// of a draw that was outside the last picture: a piece coming in is not the equal one that went out.
fn gaps(prev: &[[f32; 4]], cur: &[[f32; 4]], camera: Option<&[[f64; 4]; 4]>, width: f32) -> (f64, f64) {
    let none = (f64::INFINITY, f64::INFINITY);
    if prev.len() != cur.len() || cur.is_empty() {
        return none;
    }
    let (mut with_camera, mut still) = (0.0f64, 0.0f64);
    let (mut seen, mut was_shown) = (false, camera.is_none());
    let take = cur.len().min(6);
    for k in 0..take {
        let vi = if take == 1 { 0 } else { k * (cur.len() - 1) / (take - 1) };
        let (a, b) = (prev[vi], cur[vi]);
        let from = camera.and_then(|m| project_pos(m, b));
        was_shown |= from.is_some_and(|p| on_screen(p, width));
        if eff_w(a[3]) <= 0.0 || eff_w(b[3]) <= 0.0 {
            // Behind the camera there is no place on screen: both must agree that it is there.
            let side = from.map_or(b[3], |p| p[3]);
            if (eff_w(side) <= 0.0) != (eff_w(a[3]) <= 0.0) {
                return none;
            }
            continue;
        }
        seen = true;
        still = still.max(dist_sq_xy([a[0], a[1]], [b[0], b[1]]));
        with_camera = match from {
            Some(p) if p[3] > 0.0 => with_camera.max(dist_sq_xy([a[0], a[1]], [p[0], p[1]])),
            _ => f64::INFINITY,
        };
    }
    if !seen {
        return none;
    }
    (with_camera.sqrt(), if was_shown { still.sqrt() } else { f64::INFINITY })
}

/// Pairs the 3D draws. Equal pieces come and go as the camera turns, so neither the order nor being the only one of its
/// kind says which is which: only a draw found where it should have been is taken. The rest follow the camera.
#[allow(clippy::too_many_arguments)]
fn match_3d<K: Copy + Eq + Hash>(
    prev_info: &[DrawInfo<K>],
    prev_pos: &[&[[f32; 4]]],
    cur_info: &[DrawInfo<K>],
    cur_pos: &[&[[f32; 4]]],
    camera: Option<&[[f64; 4]; 4]>,
    width: f32,
    matches: &mut [Option<usize>],
    prev_taken: &mut [bool],
) {
    let width_f = width as f64;
    for by_mesh in [true, false] {
        let mut left: HashMap<(MatchKey<K>, u64), Vec<usize>, Quick> = HashMap::default();
        for (pi, d) in prev_info.iter().enumerate() {
            if !d.is_2d && !prev_taken[pi] {
                left.entry((d.key, if by_mesh { d.mesh } else { 0 })).or_default().push(pi);
            }
        }
        // Pieces of the world first (within 1% of the width), then what moves by itself (5%); the closest pairs first.
        let mut found: Vec<(bool, f64, usize, usize)> = Vec::new();
        for (ci, d) in cur_info.iter().enumerate() {
            if d.is_2d || matches[ci].is_some() {
                continue;
            }
            for &pi in left.get(&(d.key, if by_mesh { d.mesh } else { 0 })).into_iter().flatten() {
                let (with_camera, still) = gaps(prev_pos[pi], cur_pos[ci], camera, width);
                let gap = with_camera.min(still);
                if gap <= width_f * 0.05 {
                    found.push((with_camera > width_f * 0.01, gap, ci, pi));
                }
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for (_, _, ci, pi) in found {
            if matches[ci].is_none() && !prev_taken[pi] {
                matches[ci] = Some(pi);
                prev_taken[pi] = true;
            }
        }
    }
}

/// Re-attaches unmatched 3D sub-meshes (e.g., character robe/limbs moving >5% of width) when they
/// share the exact same welded vertices as a matched moving draw in both `prev` and `cur`.
#[allow(clippy::too_many_arguments)]
fn weld_unmatched_3d<K: Copy + Eq + Hash>(
    prev_by_full: &HashMap<(MatchKey<K>, u64), Vec<usize>, Quick>,
    prev_pos: &[&[[f32; 4]]],
    cur_info: &[DrawInfo<K>],
    cur_pos: &[&[[f32; 4]]],
    camera: &[[f64; 4]; 4],
    matches: &mut [Option<usize>],
    prev_taken: &mut [bool],
) {
    let any_candidate = cur_info.iter().enumerate().any(|(ci, d)| {
        !d.is_2d
            && prev_by_full.get(&(d.key, d.mesh)).is_some_and(|ps| {
                (matches[ci].is_none() && ps.iter().any(|&pi| !prev_taken[pi])) || ps.len() >= 2
            })
    });
    if !any_candidate {
        return;
    }

    let seam_hits = |welded: &HashMap<(u32, u32, u32), [f32; 4], Quick>, ci: usize, pi: usize| -> usize {
        let (c_slice, p_slice) = (cur_pos[ci], prev_pos[pi]);
        if p_slice.len() != c_slice.len() {
            return 0;
        }
        let mut hits = 0usize;
        for (&c, &p) in c_slice.iter().zip(p_slice) {
            if eff_w(c[3]) <= 0.0 || eff_w(p[3]) <= 0.0 {
                continue;
            }
            if let Some(&wp) = welded.get(&(c[0].to_bits(), c[1].to_bits(), c[2].to_bits())) {
                if (p[3] > 0.0) == (wp[3] > 0.0) && dist_sq_xy([p[0], p[1]], [wp[0], wp[1]]) <= 2.25 {
                    hits += 1;
                }
            }
        }
        hits
    };

    let mut welded: HashMap<(u32, u32, u32), [f32; 4], Quick> = HashMap::default();
    let add_welded = |welded: &mut HashMap<(u32, u32, u32), [f32; 4], Quick>, ci: usize, pi: usize| {
        let (c_slice, p_slice) = (cur_pos[ci], prev_pos[pi]);
        if c_slice.len() != p_slice.len() || c_slice.is_empty() {
            return;
        }
        let take = c_slice.len().min(16);
        let mut moving = false;
        for k in 0..take {
            let vi = if take == 1 { 0 } else { k * (c_slice.len() - 1) / (take - 1) };
            let (p, c) = (p_slice[vi], c_slice[vi]);
            if eff_w(p[3]) <= 0.0 || eff_w(c[3]) <= 0.0 {
                continue;
            }
            if let Some(proj) = project_pos(camera, c) {
                if dist_sq_xy([p[0], p[1]], [proj[0], proj[1]]) > 2.25 {
                    moving = true;
                    break;
                }
            }
        }
        if !moving {
            return;
        }
        for (&c, &p) in c_slice.iter().zip(p_slice) {
            if eff_w(c[3]) > 0.0 && eff_w(p[3]) > 0.0 && c.iter().all(|x| x.is_finite()) && p.iter().all(|x| x.is_finite()) {
                welded.entry((c[0].to_bits(), c[1].to_bits(), c[2].to_bits())).or_insert(p);
            }
        }
    };

    let mut owner_of = vec![None; prev_pos.len()];
    let mut dup_matched = Vec::new();
    for (ci, &m) in matches.iter().enumerate() {
        if !cur_info[ci].is_2d {
            if let Some(pi) = m {
                owner_of[pi] = Some(ci);
                let is_unique = prev_by_full.get(&(cur_info[ci].key, cur_info[ci].mesh)).is_some_and(|ps| ps.len() == 1);
                if is_unique {
                    add_welded(&mut welded, ci, pi);
                } else {
                    dup_matched.push((ci, pi));
                }
            }
        }
    }
    if welded.is_empty() {
        for (ci, pi) in dup_matched {
            add_welded(&mut welded, ci, pi);
        }
    }
    if welded.is_empty() {
        return;
    }

    for _pass in 0..3 {
        let mut changed = false;
        for (ci, d) in cur_info.iter().enumerate() {
            if d.is_2d || matches[ci].is_some() {
                continue;
            }
            let Some(cands) = prev_by_full.get(&(d.key, d.mesh)) else { continue };
            let mut best: Option<(usize, usize)> = None;
            for &pi in cands {
                if prev_taken[pi] {
                    continue;
                }
                let hits = seam_hits(&welded, ci, pi);
                if hits >= 2 && best.is_none_or(|(_, bh)| hits > bh) {
                    best = Some((pi, hits));
                }
            }
            if let Some((pi, _)) = best {
                matches[ci] = Some(pi);
                prev_taken[pi] = true;
                owner_of[pi] = Some(ci);
                add_welded(&mut welded, ci, pi);
                changed = true;
            }
        }
        // Repair misassigned duplicate sub-meshes (e.g. repeated moving creatures) by swapping
        // only when the current owner has no welded seam of its own.
        for (ci, d) in cur_info.iter().enumerate() {
            if d.is_2d {
                continue;
            }
            let Some(cands) = prev_by_full.get(&(d.key, d.mesh)) else { continue };
            if cands.len() < 2 {
                continue;
            }
            let cur_pi = matches[ci];
            if cur_pi.is_some_and(|pi| seam_hits(&welded, ci, pi) >= 2) {
                continue;
            }
            let mut best: Option<(usize, usize)> = None;
            for &pi in cands {
                if Some(pi) == cur_pi {
                    continue;
                }
                if let Some(owner) = owner_of[pi] {
                    // Never turn a matched owner into None/C; only swap M<->M when owner has no seam.
                    if owner == ci || cur_pi.is_none() || seam_hits(&welded, owner, pi) >= 2 {
                        continue;
                    }
                }
                let hits = seam_hits(&welded, ci, pi);
                if hits >= 2 && best.is_none_or(|(_, bh)| hits > bh) {
                    best = Some((pi, hits));
                }
            }
            if let Some((pi_new, _)) = best {
                let owner = owner_of[pi_new];
                matches[ci] = Some(pi_new);
                prev_taken[pi_new] = true;
                owner_of[pi_new] = Some(ci);
                if let Some(ow) = owner {
                    matches[ow] = cur_pi;
                    if let Some(old) = cur_pi {
                        owner_of[old] = Some(ow);
                    }
                } else if let Some(old) = cur_pi {
                    prev_taken[old] = false;
                    owner_of[old] = None;
                }
                add_welded(&mut welded, ci, pi_new);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

pub struct FramePlan {
    pub matches: Vec<Option<usize>>,
    pub camera: Option<[[f64; 4]; 4]>,
    pub cut: bool,
}

/// Fits the 3D camera transform `M` from unique full-key pairs, matches 3D and 2D draws,
/// and flags a cut when `M` is missing with an unmatched visible 3D draw or over half of
/// 3D vertices are unmatched.
pub fn plan_frame<K: Copy + Eq + Hash>(
    prev_info: &[DrawInfo<K>],
    prev_pos: &[&[[f32; 4]]],
    cur_info: &[DrawInfo<K>],
    cur_pos: &[&[[f32; 4]]],
    width: f32,
) -> FramePlan {
    let mut matches = vec![None; cur_info.len()];
    if prev_info.is_empty() || cur_info.is_empty() {
        let any_vis_3d = cur_pos.iter().enumerate().any(|(i, pos)| {
            !cur_info[i].is_2d && pos.iter().any(|&p| on_screen(p, width))
        });
        return FramePlan { matches, camera: None, cut: any_vis_3d };
    }

    let mut prev_by_full: HashMap<(MatchKey<K>, u64), Vec<usize>, Quick> =
        HashMap::with_capacity_and_hasher(prev_info.len(), Quick::default());
    for (pi, d) in prev_info.iter().enumerate() {
        prev_by_full.entry((d.key, d.mesh)).or_default().push(pi);
    }
    let mut cur_by_full: HashMap<(MatchKey<K>, u64), Vec<usize>, Quick> =
        HashMap::with_capacity_and_hasher(cur_info.len(), Quick::default());
    for (ci, d) in cur_info.iter().enumerate() {
        cur_by_full.entry((d.key, d.mesh)).or_default().push(ci);
    }

    let mut prev_taken = vec![false; prev_info.len()];
    let mut unique_3d = Vec::new();
    let max_2d_d2 = if width.is_finite() && width > 0.0 { (width as f64 * 0.05).powi(2) } else { 0.0 };

    // Step 1: Unique full-key pairs (those in 3D only tell the camera's motion; 2D uses a 5% guard).
    for (fk, cur_list) in &cur_by_full {
        let Some(prev_list) = prev_by_full.get(fk) else { continue };
        if cur_list.len() == 1 && prev_list.len() == 1 {
            let (pi, ci) = (prev_list[0], cur_list[0]);
            if cur_info[ci].is_2d != prev_info[pi].is_2d {
                continue;
            }
            if cur_info[ci].is_2d {
                if dist_sq_xy([prev_info[pi].first_pos[0], prev_info[pi].first_pos[1]], [cur_info[ci].first_pos[0], cur_info[ci].first_pos[1]]) <= max_2d_d2 {
                    matches[ci] = Some(pi);
                    prev_taken[pi] = true;
                }
            } else {
                unique_3d.push((pi, ci));
            }
        }
    }

    // Step 2: Fit camera M from unique 3D pairs, match all 3D draws, then refit M on all matched 3D pairs
    // so rooms with many duplicate meshes cannot lock M onto a small moving/character subset.
    let mut camera = fit_camera(&unique_3d, prev_pos, cur_pos, width);

    match_3d(prev_info, prev_pos, cur_info, cur_pos, camera.as_ref(), width, &mut matches, &mut prev_taken);

    if camera.is_some() {
        let all_3d: Vec<(usize, usize)> = matches
            .iter()
            .enumerate()
            .filter_map(|(ci, &m)| (!cur_info[ci].is_2d).then_some(m.map(|pi| (pi, ci))).flatten())
            .collect();
        if all_3d.len() > unique_3d.len() {
            camera = fit_camera(&all_3d, prev_pos, cur_pos, width);
        }
    }
    if let Some(cam) = camera.as_ref() {
        weld_unmatched_3d(&prev_by_full, prev_pos, cur_info, cur_pos, cam, &mut matches, &mut prev_taken);
    }

    // Step 3: 2D draws, the nearest: first of the same mesh, then without it (buffers written anew each frame).
    for by_mesh in [true, false] {
        let mut left: HashMap<(MatchKey<K>, u64), Vec<usize>, Quick> = HashMap::default();
        for (pi, d) in prev_info.iter().enumerate() {
            if d.is_2d && !prev_taken[pi] {
                left.entry((d.key, if by_mesh { d.mesh } else { 0 })).or_default().push(pi);
            }
        }
        for (ci, d) in cur_info.iter().enumerate() {
            if !d.is_2d || matches[ci].is_some() {
                continue;
            }
            let Some(list) = left.get_mut(&(d.key, if by_mesh { d.mesh } else { 0 })) else { continue };
            let gap = |pi: usize| {
                let p = prev_info[pi].first_pos;
                dist_sq_xy([p[0], p[1]], [d.first_pos[0], d.first_pos[1]])
            };
            let best = (0..list.len()).min_by(|&a, &b| gap(list[a]).total_cmp(&gap(list[b])));
            if let Some(pos) = best.filter(|&pos| gap(list[pos]) <= max_2d_d2) {
                let pi = list.swap_remove(pos);
                matches[ci] = Some(pi);
                prev_taken[pi] = true;
            }
        }
    }

    // Check 2D average guard and 3D cut rules (all-or-nothing when M is None).
    let mut total_3d = 0u64;
    let mut unmatched_3d = 0u64;
    let mut missing_vis_3d_without_cam = false;
    for (i, m) in matches.iter_mut().enumerate() {
        let is_2d = cur_info[i].is_2d;
        let vcount = cur_pos[i].len() as u64;
        if is_2d {
            if let Some(pi) = *m {
                if !move_within_guard_2d(prev_pos[pi], cur_pos[i], width) {
                    *m = None;
                }
            }
        } else {
            total_3d += vcount;
            if m.is_none() {
                unmatched_3d += vcount;
                if camera.is_none() && cur_pos[i].iter().any(|&p| on_screen(p, width)) {
                    missing_vis_3d_without_cam = true;
                }
            }
        }
    }

    let cut = missing_vis_3d_without_cam || (total_3d > 0 && unmatched_3d * 2 > total_3d);
    if cut {
        matches.fill(None);
        return FramePlan { matches, camera: None, cut: true };
    }
    FramePlan { matches, camera, cut: false }
}

fn move_within_guard_2d(prev: &[[f32; 4]], cur: &[[f32; 4]], width: f32) -> bool {
    if prev.len() != cur.len() || !width.is_finite() || width <= 0.0 {
        return false;
    }
    let (mut sum, mut count) = (0.0f64, 0u32);
    for (a, b) in prev.iter().zip(cur) {
        if on_screen(*a, width) || on_screen(*b, width) {
            sum += (b[0] - a[0]).hypot(b[1] - a[1]) as f64;
            count += 1;
        }
    }
    count > 0 && sum <= count as f64 * width as f64 * 0.05
}

/// Pure decision for whether a step received by the tween thread may blend against `prev_id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepAction {
    /// Blend `prev` into `cur` unless `plan_frame` flags a cut.
    Plan,
    /// Skip blending and publish the real output image instead.
    OutputCopy,
    /// Nothing to render or publish for this step.
    Drop,
}

#[allow(clippy::too_many_arguments)]
pub fn step_action(
    prev_id: Option<u64>,
    step_id: u64,
    torn: bool,
    has_rt: bool,
    skipped: bool,
    has_chunks: bool,
    has_ticks: bool,
) -> StepAction {
    if !has_rt {
        return StepAction::Drop;
    }
    if skipped {
        return StepAction::OutputCopy;
    }
    if !has_ticks {
        return StepAction::Drop;
    }
    let consecutive = prev_id.is_some_and(|p| p.checked_add(1) == Some(step_id));
    if torn || !consecutive || !has_chunks {
        return StepAction::OutputCopy;
    }
    StepAction::Plan
}

/// Step id to keep as `prev` after handling a step; `None` prevents blending across it.
pub fn next_prev_id(step_id: u64, torn: bool, has_rt: bool, has_draws: bool) -> Option<u64> {
    if torn || !has_rt || !has_draws { None } else { Some(step_id) }
}

/// Emits fixed-grid tick times inside each smoothed game step `[start, start + STEP_PERIOD)`.
pub struct Clock {
    rate: u32,
    start: Option<f64>,
    grid_origin: f64,
    next_tick: i64,
}

impl Clock {
    pub fn new(rate: u32) -> Self {
        Self { rate, start: None, grid_origin: 0.0, next_tick: 0 }
    }

    pub fn set_rate(&mut self, rate: u32) {
        if self.rate != rate {
            self.rate = rate;
            self.start = None;
        }
    }

    /// Returns `(tick_time_secs, blend_t)` for each tick belonging to the step flipped at `now`.
    pub fn step(&mut self, now: f64) -> Vec<(f64, f32)> {
        if self.rate == 0 || !now.is_finite() {
            return Vec::new();
        }
        let start = match self.start {
            Some(last) if (now - (last + STEP_PERIOD)).abs() <= 2.0 * STEP_PERIOD => {
                let expected = last + STEP_PERIOD;
                expected + 0.1 * (now - expected)
            }
            _ => {
                self.grid_origin = now;
                self.next_tick = 0;
                now
            }
        };
        self.start = Some(start);
        let end = start + STEP_PERIOD;
        let tick_period = 1.0 / self.rate as f64;
        let max_t = f32::from_bits(1.0f32.to_bits() - 1);
        let mut out = Vec::new();
        loop {
            let tick = self.grid_origin + self.next_tick as f64 * tick_period;
            if tick >= end {
                break;
            }
            let t = (((tick - start) / STEP_PERIOD).max(0.0) as f32).min(max_t);
            out.push((tick, t));
            self.next_tick += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 640.0;
    const H: f32 = 480.0;
    const NEAR: f64 = 0.5;
    const ZMAX: f64 = 16_777_215.0;

    fn proj(cam_pos: [f64; 3], yaw: f64, p: [f64; 3]) -> [f32; 4] {
        let dx = p[0] - cam_pos[0];
        let dy = p[1] - cam_pos[1];
        let dz = p[2] - cam_pos[2];
        let (sy, cy) = yaw.sin_cos();
        let vx = dx * cy - dz * sy;
        let vy = dy;
        let vz = dx * sy + dz * cy;
        let f = 480.0;
        let x = W as f64 * 0.5 + f * vx / vz;
        let y = H as f64 * 0.5 - f * vy / vz;
        let z = (1.0 - NEAR / vz) * ZMAX;
        [x as f32, y as f32, z as f32, vz as f32]
    }

    fn world_scene() -> Vec<Vec<[f64; 3]>> {
        let mut quads = Vec::new();
        // Wall grid in front of the camera.
        for gx in -3..=3 {
            for gy in 0..=2 {
                let (x0, y0, z) = (gx as f64 * 2.0, gy as f64 * 2.0, 10.0);
                quads.push(vec![[x0, y0, z], [x0 + 2.0, y0, z], [x0 + 2.0, y0 + 2.0, z], [x0, y0 + 2.0, z]]);
            }
        }
        // Floor grid running under and behind the camera.
        for gx in -3..=3 {
            for gz in -1..=5 {
                let (x0, z0, y) = (gx as f64 * 2.0, gz as f64 * 2.0, -1.5);
                quads.push(vec![[x0, y, z0], [x0 + 2.0, y, z0], [x0 + 2.0, y, z0 + 2.0], [x0, y, z0 + 2.0]]);
            }
        }
        quads
    }

    fn info_for(state: u32, mesh: u64, pos: &[[f32; 4]]) -> DrawInfo<u32> {
        DrawInfo {
            key: MatchKey { idx_count: 6, vert_count: pos.len() as u32, state },
            mesh,
            first_pos: pos[0],
            is_2d: draw_is_2d(pos),
        }
    }

    #[test]
    fn camera_fit_tracks_yaw_and_move_and_closes_missing_piece_seams() {
        let quads = world_scene();
        let yaw_prev = 0.0;
        let yaw_cur = 8.0f64.to_radians();
        let pos_prev = [0.0, 0.0, 0.0];
        let pos_cur = [0.4, 0.1, 0.3];

        let all_prev: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj(pos_prev, yaw_prev, p)).collect()).collect();
        let all_cur: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj(pos_cur, yaw_cur, p)).collect()).collect();

        // Remove a few pieces from prev so they are unmatched in cur.
        let missing = [3usize, 10, 25];
        let prev_info: Vec<_> = all_prev.iter().enumerate().filter(|(i, _)| !missing.contains(i)).map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();
        let prev_refs: Vec<&[[f32; 4]]> = all_prev.iter().enumerate().filter(|(i, _)| !missing.contains(i)).map(|(_, v)| v.as_slice()).collect();
        let cur_info: Vec<_> = all_cur.iter().enumerate().map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();
        let cur_refs: Vec<&[[f32; 4]]> = all_cur.iter().map(|v| v.as_slice()).collect();

        let plan = plan_frame(&prev_info, &prev_refs, &cur_info, &cur_refs, W);
        assert!(!plan.cut);
        let m = plan.camera.expect("camera fit should succeed");

        // Every projected vertex agrees with prev within 0.1 px on screen.
        for (i, q) in all_cur.iter().enumerate() {
            for (vi, &c) in q.iter().enumerate() {
                if eff_w(c[3]) > 0.0 && on_screen(c, W) {
                    let pred = project_pos(&m, c).expect("project");
                    let err = (pred[0] - all_prev[i][vi][0]).hypot(pred[1] - all_prev[i][vi][1]);
                    assert!(err < 0.1, "quad {i} v {vi} err={err}");
                }
            }
        }

        // Corners shared between a missing piece and a matched neighbour agree within 0.1 px at t=0.3.
        let t = 0.3;
        let miss = 3usize; // wall quad (gx=-2, gy=0) shares [1] with (gx=-1, gy=0) [0]
        let neigh = 6usize;
        assert_eq!(all_cur[miss][1], all_cur[neigh][0]);
        assert!(plan.matches[miss].is_none());
        let neigh_pi = plan.matches[neigh].expect("neighbour matched");
        let b_miss = blend_camera(&m, all_cur[miss][1], t);
        let b_neigh = blend(prev_refs[neigh_pi][0], all_cur[neigh][0], t);
        let seam_err = (b_miss[0] - b_neigh[0]).hypot(b_miss[1] - b_neigh[1]);
        assert!(seam_err < 0.1, "seam_err={seam_err}");
    }

    #[test]
    fn camera_fit_ignores_one_third_moving_draws() {
        let quads = world_scene();
        let yaw_cur = 8.0f64.to_radians();
        let pos_cur = [0.3, 0.0, 0.2];
        let prev: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.0; 3], 0.0, p)).collect()).collect();
        let mut cur: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj(pos_cur, yaw_cur, p)).collect()).collect();
        // Make a third of the draws move independently.
        for (i, q) in cur.iter_mut().enumerate() {
            if i % 3 == 0 {
                for v in q.iter_mut() {
                    v[0] += 35.0;
                    v[1] -= 20.0;
                }
            }
        }
        let prev_info: Vec<_> = prev.iter().enumerate().map(|(i, v)| info_for(1, i as u64, v)).collect();
        let cur_info: Vec<_> = cur.iter().enumerate().map(|(i, v)| info_for(1, i as u64, v)).collect();
        let prev_refs: Vec<&[[f32; 4]]> = prev.iter().map(|v| v.as_slice()).collect();
        let cur_refs: Vec<&[[f32; 4]]> = cur.iter().map(|v| v.as_slice()).collect();

        let plan = plan_frame(&prev_info, &prev_refs, &cur_info, &cur_refs, W);
        assert!(!plan.cut);
        let m = plan.camera.expect("robust fit should survive 1/3 outliers");
        for (i, q) in cur.iter().enumerate().filter(|(i, _)| i % 3 != 0) {
            let v = q[0];
            if on_screen(v, W) {
                let pred = project_pos(&m, v).expect("project");
                let err = (pred[0] - prev[i][0][0]).hypot(pred[1] - prev[i][0][1]);
                assert!(err < 0.1, "static quad {i} err={err}");
            }
        }
    }

    #[test]
    fn screen_fixed_character_matches_and_stays_put_while_world_turns() {
        let quads = world_scene();
        let yaw_cur = 8.0f64.to_radians();
        let mut prev: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.0; 3], 0.0, p)).collect()).collect();
        let mut cur: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.2, 0.0, 0.1], yaw_cur, p)).collect()).collect();
        let hero = vec![
            [300.0, 260.0, 0.5 * ZMAX as f32, 3.0],
            [340.0, 260.0, 0.5 * ZMAX as f32, 3.0],
            [340.0, 340.0, 0.5 * ZMAX as f32, 3.0],
            [300.0, 340.0, 0.5 * ZMAX as f32, 3.0],
        ];
        prev.push(hero.clone());
        cur.push(hero.clone());
        let prev_info: Vec<_> = prev.iter().enumerate().map(|(i, v)| info_for(1, if i + 1 == prev.len() { 9999 } else { i as u64 }, v)).collect();
        let cur_info: Vec<_> = cur.iter().enumerate().map(|(i, v)| info_for(1, if i + 1 == cur.len() { 8888 } else { i as u64 }, v)).collect();
        let prev_refs: Vec<&[[f32; 4]]> = prev.iter().map(|v| v.as_slice()).collect();
        let cur_refs: Vec<&[[f32; 4]]> = cur.iter().map(|v| v.as_slice()).collect();

        let plan = plan_frame(&prev_info, &prev_refs, &cur_info, &cur_refs, W);
        assert!(!plan.cut);
        let hero_idx = cur.len() - 1;
        assert_eq!(plan.matches[hero_idx], Some(hero_idx));
        let blended = blend(prev[hero_idx][0], cur[hero_idx][0], 0.3);
        assert!((blended[0] - hero[0][0]).abs() < 1e-4 && (blended[1] - hero[0][1]).abs() < 1e-4);
    }

    #[test]
    fn equal_instance_groups_pair_by_place_and_too_few_pairs_cut_when_unmatched() {
        let q = vec![[100.0, 100.0, 0.5, 4.0], [150.0, 100.0, 0.5, 4.0], [150.0, 150.0, 0.5, 4.0], [100.0, 150.0, 0.5, 4.0]];
        let q2 = q.iter().map(|p| [p[0] + 200.0, p[1], p[2], p[3]]).collect::<Vec<_>>();
        let q3 = q.iter().map(|p| [p[0] + 400.0, p[1], p[2], p[3]]).collect::<Vec<_>>();
        let prev_pos: Vec<&[[f32; 4]]> = vec![&q, &q2];
        let cur_pos: Vec<&[[f32; 4]]> = vec![&q2, &q];
        let prev_info = vec![info_for(1, 50, &q), info_for(1, 50, &q2)];
        let cur_info = vec![info_for(1, 50, &q2), info_for(1, 50, &q)];
        let plan = plan_frame(&prev_info, &prev_pos, &cur_info, &cur_pos, W);
        assert!(plan.camera.is_none());
        assert!(!plan.cut);
        assert_eq!(plan.matches, vec![Some(1), Some(0)], "equal pieces pair by place, whatever their order");

        // Too few unique pairs (camera is None) + an unmatched visible 3D draw -> cut.
        let cur_pos2: Vec<&[[f32; 4]]> = vec![&q, &q2, &q3];
        let cur_info2 = vec![info_for(1, 50, &q), info_for(1, 50, &q2), info_for(2, 99, &q3)];
        let plan2 = plan_frame(&prev_info, &prev_pos, &cur_info2, &cur_pos2, W);
        assert!(plan2.camera.is_none());
        assert!(plan2.cut);
    }

    #[test]
    fn an_equal_piece_coming_in_is_not_the_one_that_went_out() {
        let quads = world_scene();
        let yaw = 8.0 * std::f64::consts::PI / 180.0;
        let shot = |yaw: f64| -> Vec<Vec<[f32; 4]>> {
            quads.iter().map(|q| q.iter().map(|&p| proj([0.0; 3], yaw, p)).collect()).collect()
        };
        let (prev, cur) = (shot(0.0), shot(yaw));
        // The last two pieces are the same mesh: one was drawn only before, the other only now.
        let n = quads.len();
        let (out, inn) = (n - 1, 0);
        let pick = |all: &[Vec<[f32; 4]>], skip: usize| -> (Vec<DrawInfo<u32>>, Vec<Vec<[f32; 4]>>) {
            (0..n)
                .filter(|&i| i != skip)
                .map(|i| (info_for(1, if i == out || i == inn { 777 } else { i as u64 }, &all[i]), all[i].clone()))
                .unzip()
        };
        let (prev_info, prev_pos) = pick(&prev, inn);
        let (cur_info, cur_pos) = pick(&cur, out);
        let a: Vec<&[[f32; 4]]> = prev_pos.iter().map(|v| v.as_slice()).collect();
        let b: Vec<&[[f32; 4]]> = cur_pos.iter().map(|v| v.as_slice()).collect();
        let plan = plan_frame(&prev_info, &a, &cur_info, &b, W);
        assert!(plan.camera.is_some() && !plan.cut);
        assert_eq!(plan.matches[0], None);
        for (i, m) in plan.matches.iter().enumerate().skip(1) {
            let shown = b[i].iter().all(|&p| on_screen(p, W)) && a[i.min(a.len() - 1)].iter().all(|&p| p[3] > 0.0);
            assert!(m.is_some() || !shown, "piece {i}");
        }
    }

    #[test]
    fn real_camera_cut_is_detected() {
        let quads = world_scene();
        let prev: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.0; 3], 0.0, p)).collect()).collect();
        // Totally different room/pose: scramble vertices per draw so no single M fits.
        let mut cur: Vec<Vec<[f32; 4]>> = Vec::new();
        for (i, q) in quads.iter().enumerate() {
            let yaw = ((i * 37) % 180) as f64 * std::f64::consts::PI / 180.0 - 1.5;
            let shift = [(i % 5) as f64 * 1.5 - 3.0, (i % 3) as f64 - 1.0, (i % 4) as f64];
            cur.push(q.iter().map(|&p| proj(shift, yaw, p)).collect());
        }
        let prev_info: Vec<_> = prev.iter().enumerate().map(|(i, v)| info_for(1, i as u64, v)).collect();
        let prev_refs: Vec<&[[f32; 4]]> = prev.iter().map(|v| v.as_slice()).collect();
        let cur_refs: Vec<&[[f32; 4]]> = cur.iter().map(|v| v.as_slice()).collect();
        // Ensure fit_camera itself rejects the scrambled cut directly.
        let pairs: Vec<_> = (0..prev.len()).map(|i| (i, i)).collect();
        assert!(fit_camera(&pairs, &prev_refs, &cur_refs, W).is_none());

        // Add one unmatched visible 3D draw to match real cut conditions when M fails.
        let mut cur_all = cur;
        let extra = vec![[100.0, 100.0, 0.5 * ZMAX as f32, 3.0]; 4];
        cur_all.push(extra);
        let cur_info_all: Vec<_> = cur_all.iter().enumerate().map(|(i, v)| info_for(1, i as u64, v)).collect();
        let cur_refs_all: Vec<&[[f32; 4]]> = cur_all.iter().map(|v| v.as_slice()).collect();

        let plan = plan_frame(&prev_info, &prev_refs, &cur_info_all, &cur_refs_all, W);
        assert!(plan.camera.is_none());
        assert!(plan.cut);
    }

    #[test]
    fn blend_endpoints_return_a_and_b() {
        let a = [120.5, 240.25, 0.3, 4.0];
        let b = [480.75, 100.0, 0.8, 10.0];
        assert_eq!(blend(a, b, 0.0), a);
        assert_eq!(blend(a, b, 1.0), b);
    }

    #[test]
    fn blend_perspective_differs_from_screen_lerp() {
        let a = [100.0, 50.0, 0.2, 2.0];
        let b = [500.0, 50.0, 0.8, 10.0];
        let mid = blend(a, b, 0.5);
        let expected_x = 2600.0 / 6.0;
        let expected_z = (0.2 * 2.0 + 0.8 * 10.0) * 0.5 / 6.0;
        assert!((mid[0] - expected_x).abs() < 1e-4, "mid={mid:?}");
        assert!((mid[0] - 300.0).abs() > 100.0, "must not match naive screen lerp");
        assert!((mid[2] - expected_z).abs() < 1e-5, "mid={mid:?}");
        assert!((mid[3] - 6.0).abs() < 1e-5, "mid={mid:?}");
    }

    #[test]
    fn blend_3d_handles_negative_w_and_fallbacks_only_when_degenerate() {
        let a = [100.0, 200.0, 0.5, -2.0];
        let b = [300.0, 200.0, 0.5, 4.0];
        // w = -2 * 0.5 + 4 * 0.5 = 1.0, x = (-200 * 0.5 + 1200 * 0.5) / 1.0 = 500.0
        let mid = blend(a, b, 0.5);
        assert!((mid[0] - 500.0).abs() < 1e-4 && (mid[3] - 1.0).abs() < 1e-5, "mid={mid:?}");
        // w crossing exact zero or non-finite falls back to b.
        assert_eq!(blend([10.0, 20.0, 0.5, -1.0], [30.0, 40.0, 0.5, 1.0], 0.5), [30.0, 40.0, 0.5, 1.0]);
        assert_eq!(blend([f32::NAN, 0.0, 0.0, 2.0], b, 0.5), b);
    }

    #[test]
    fn blend_2d_is_plain_lerp_with_exact_w_one() {
        let a = [10.0, 20.0, 0.1, 1.00004];
        let b = [50.0, 60.0, 0.5, 0.99995];
        assert_eq!(blend(a, b, 0.25), [20.0, 30.0, 0.2, 1.0]);
        assert_eq!(blend([0.0, 0.0, 0.0, 0.0], [100.0, 200.0, 1.0, 1.0], 0.5), [50.0, 100.0, 0.5, 1.0]);
    }

    #[test]
    fn clock_tracks_100hz_from_5994_flips_cleanly_and_with_jitter() {
        for with_jitter in [false, true] {
            let mut clock = Clock::new(100);
            let mut all = Vec::new();
            let mut seed = 0x1234_5678_9ABC_DEF0u64;
            let flips = 600;
            for i in 0..flips {
                let jitter = if with_jitter {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let u = ((seed >> 33) as f64) / (u32::MAX as f64 / 2.0) - 1.0;
                    u * 0.003
                } else {
                    0.0
                };
                let now = (i as f64 * STEP_PERIOD + jitter).max(0.0);
                all.extend(clock.step(now));
            }
            let elapsed = flips as f64 * STEP_PERIOD;
            let rate = all.len() as f64 / elapsed;
            assert!((rate - 100.0).abs() <= 1.0, "jitter={with_jitter} rate={rate} count={}", all.len());
            for pair in all.windows(2) {
                assert!(pair[1].0 > pair[0].0, "ticks not ascending: {pair:?}");
            }
            for &(_, t) in &all {
                assert!((0.0..1.0).contains(&t), "t out of [0, 1): {t}");
            }
        }
    }

    #[test]
    fn clock_restarts_after_stall() {
        let mut clock = Clock::new(120);
        assert!(!clock.step(0.0).is_empty());
        let _ = clock.step(STEP_PERIOD);
        let after = clock.step(1.0);
        assert!(!after.is_empty());
        assert!((after[0].0 - 1.0).abs() < 1e-9);
        assert_eq!(after[0].1, 0.0);
    }

    #[test]
    fn skipped_step_is_never_blended_across() {
        // Step 1 arrives with no previous frame -> output copy, becomes prev.
        assert_eq!(step_action(None, 1, false, true, false, true, true), StepAction::OutputCopy);
        let prev = next_prev_id(1, false, true, true);
        assert_eq!(prev, Some(1));

        // Step 2 is dropped (late), so step 3 arrives seeing prev=1 != 2 -> must NOT blend.
        assert_eq!(step_action(prev, 3, false, true, false, true, true), StepAction::OutputCopy);
        let prev = next_prev_id(3, false, true, true);
        assert_eq!(prev, Some(3));

        // Step 4 follows step 3 directly -> allowed to plan.
        assert_eq!(step_action(prev, 4, false, true, false, true, true), StepAction::Plan);

        // Torn step publishes output copy and clears prev so step 6 cannot blend from step 4.
        assert_eq!(step_action(prev, 5, true, true, false, true, true), StepAction::OutputCopy);
        let prev = next_prev_id(5, true, true, true);
        assert_eq!(prev, None);
        assert_eq!(step_action(prev, 6, false, true, false, true, true), StepAction::OutputCopy);

        // Missing RT drops and clears prev; wall-clock skip always publishes output copy.
        assert_eq!(step_action(Some(6), 7, false, false, false, true, true), StepAction::Drop);
        assert_eq!(next_prev_id(7, false, false, true), None);
        assert_eq!(step_action(Some(7), 8, false, true, true, true, false), StepAction::OutputCopy);
        assert_eq!(step_action(Some(8), 9, false, true, false, true, false), StepAction::Drop);
        assert_eq!(step_action(Some(9), 10, false, true, false, false, true), StepAction::OutputCopy);
    }

    #[test]
    fn slice_blenders_match_scalar_helpers() {
        let a2 = [[10.0, 20.0, 0.1, 1.0], [30.0, 40.0, 0.5, 1.0]];
        let b2 = [[50.0, 60.0, 0.5, 1.0], [90.0, 80.0, 0.9, 1.0]];
        let mut out = [[0.0; 4]; 2];
        blend_2d_slice(&a2, &b2, &mut out, 0.25);
        for i in 0..2 {
            assert_eq!(out[i], blend(a2[i], b2[i], 0.25));
        }
        blend_2d_slice(&a2, &b2, &mut out, 0.0);
        assert_eq!(out, a2);
        blend_2d_slice(&a2, &b2, &mut out, 1.0);
        assert_eq!(out, b2);

        let a3 = [[100.0, 50.0, 0.2, 2.0], [100.0, 200.0, 0.5, -2.0], [10.0, 20.0, 0.5, -1.0]];
        let b3 = [[500.0, 50.0, 0.8, 10.0], [300.0, 200.0, 0.5, 4.0], [30.0, 40.0, 0.5, 1.0]];
        let mut out3 = [[0.0; 4]; 3];
        blend_3d_slice(&a3, &b3, &mut out3, 0.5);
        for i in 0..3 {
            let ref_p = blend(a3[i], b3[i], 0.5);
            for k in 0..4 {
                assert!((out3[i][k] - ref_p[k]).abs() < 1e-4, "i={i} k={k} got={:?} ref={ref_p:?}", out3[i]);
            }
        }
    }

    #[test]
    fn camera_fit_stays_exact_with_quantized_near_one_depth() {
        // Mirror HP2's real NV2A screen-space depth: near = 0.001, large scaled w, 1-ULP z quantization in f32.
        let proj_hp2 = |cam_pos: [f64; 3], yaw: f64, p: [f64; 3]| -> [f32; 4] {
            let dx = p[0] - cam_pos[0];
            let dy = p[1] - cam_pos[1];
            let dz = p[2] - cam_pos[2];
            let (sy, cy) = yaw.sin_cos();
            let vx = dx * cy - dz * sy;
            let vz = dx * sy + dz * cy;
            let f = 480.0;
            let x = W as f64 * 0.5 + f * vx / vz;
            let y = H as f64 * 0.5 - f * dy / vz;
            let z = (1.0 - 0.001 / vz) * ZMAX;
            [x as f32, y as f32, z as f32, (vz * 15_000.0) as f32]
        };

        let quads = world_scene();
        let all_prev: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj_hp2([0.0, 0.0, 0.0], 0.0, p)).collect()).collect();
        let all_cur: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj_hp2([0.2, 0.05, 0.5], 0.04, p)).collect()).collect();

        let miss = 3usize;
        let neigh = 6usize;
        let prev_info: Vec<_> = all_prev.iter().enumerate().filter(|&(i, _)| i != miss).map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();
        let prev_refs: Vec<&[[f32; 4]]> = all_prev.iter().enumerate().filter(|&(i, _)| i != miss).map(|(_, v)| v.as_slice()).collect();
        let cur_info: Vec<_> = all_cur.iter().enumerate().map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();
        let cur_refs: Vec<&[[f32; 4]]> = all_cur.iter().map(|v| v.as_slice()).collect();

        let plan = plan_frame(&prev_info, &prev_refs, &cur_info, &cur_refs, W);
        assert!(!plan.cut);
        let m = plan.camera.expect("camera fit should succeed with quantized f32 z");
        assert_eq!(all_cur[miss][1], all_cur[neigh][0]);
        let neigh_pi = plan.matches[neigh].expect("neighbour matched");
        let b_miss = blend_camera(&m, all_cur[miss][1], 0.5);
        let b_neigh = blend(prev_refs[neigh_pi][0], all_cur[neigh][0], 0.5);
        let seam_err = (b_miss[0] - b_neigh[0]).hypot(b_miss[1] - b_neigh[1]);
        assert!(seam_err < 0.1, "seam_err={seam_err}");
    }

    #[test]
    fn welds_fast_moving_character_submesh_to_matched_sibling() {
        let quads = world_scene();
        let mut prev_draws: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.0, 0.0, 0.0], 0.0, p)).collect()).collect();
        let mut cur_draws: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.1, 0.0, 0.2], 0.01, p)).collect()).collect();
        let mut prev_info: Vec<_> = prev_draws.iter().enumerate().map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();
        let mut cur_info: Vec<_> = cur_draws.iter().enumerate().map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();

        // Torso moves ~18 px (matched by match_3d); robe shares 2 seam vertices with torso
        // (1.2 px skinning slack in prev) while its hem swings 55 px (> 32 px), and trim hangs off robe.
        let torso_prev = vec![[300.0, 300.0, 0.5, 5.0], [320.0, 300.0, 0.5, 5.0], [320.0, 330.0, 0.5, 5.0], [300.0, 330.0, 0.5, 5.0]];
        let torso_cur = vec![[300.0, 282.0, 0.5, 5.0], [320.0, 282.0, 0.5, 5.0], [320.0, 312.0, 0.5, 5.0], [300.0, 312.0, 0.5, 5.0]];
        let robe_prev = vec![[301.2, 330.0, 0.5, 5.0], [320.0, 331.2, 0.5, 5.0], [330.0, 410.0, 0.5, 5.0], [290.0, 410.0, 0.5, 5.0]];
        let robe_cur = vec![[300.0, 312.0, 0.5, 5.0], [320.0, 312.0, 0.5, 5.0], [330.0, 355.0, 0.5, 5.0], [290.0, 355.0, 0.5, 5.0]];
        let trim_prev = vec![[330.0, 410.0, 0.5, 5.0], [290.0, 410.0, 0.5, 5.0], [290.0, 455.0, 0.5, 5.0], [330.0, 455.0, 0.5, 5.0]];
        let trim_cur = vec![[330.0, 355.0, 0.5, 5.0], [290.0, 355.0, 0.5, 5.0], [290.0, 400.0, 0.5, 5.0], [330.0, 400.0, 0.5, 5.0]];

        let ti = cur_draws.len();
        let ri = ti + 1;
        let mi = ti + 2;
        for (p, c) in [(torso_prev, torso_cur), (robe_prev, robe_cur), (trim_prev, trim_cur)] {
            prev_info.push(info_for(9, 999, &p));
            prev_draws.push(p);
            cur_info.push(info_for(9, 999, &c));
            cur_draws.push(c);
        }

        let prev_refs: Vec<&[[f32; 4]]> = prev_draws.iter().map(|v| v.as_slice()).collect();
        let cur_refs: Vec<&[[f32; 4]]> = cur_draws.iter().map(|v| v.as_slice()).collect();
        let plan = plan_frame(&prev_info, &prev_refs, &cur_info, &cur_refs, W);
        assert!(!plan.cut);
        assert_eq!(plan.matches[ti], Some(ti), "torso should match normally");
        assert_eq!(plan.matches[ri], Some(ri), "welded robe sub-mesh should stay attached to torso");
        assert_eq!(plan.matches[mi], Some(mi), "multi-hop welded trim should stay attached to robe");
    }

    #[test]
    fn swaps_misassigned_duplicate_submesh_to_preserve_welded_seam() {
        let quads = world_scene();
        let mut prev_draws: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.0, 0.0, 0.0], 0.0, p)).collect()).collect();
        let mut cur_draws: Vec<Vec<[f32; 4]>> = quads.iter().map(|q| q.iter().map(|&p| proj([0.0, 0.0, 0.0], 0.0, p)).collect()).collect();
        let mut prev_info: Vec<_> = prev_draws.iter().enumerate().map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();
        let mut cur_info: Vec<_> = cur_draws.iter().enumerate().map(|(i, v)| info_for(1, 100 + i as u64, v)).collect();

        // Body A (unique key 10) moves up 10 px; two identical legs (key 11, mesh 500) exist in prev:
        // legA is welded to bodyA in both prev and cur, while legB is slightly closer to legA's cur pose
        // so raw match_3d swaps them. weld_unmatched_3d must swap legA back onto bodyA's prev partner.
        let body_a_p = vec![[300.0, 300.0, 0.5, 5.0], [320.0, 300.0, 0.5, 5.0], [320.0, 320.0, 0.5, 5.0], [300.0, 320.0, 0.5, 5.0]];
        let body_a_c = vec![[300.0, 290.0, 0.5, 5.0], [320.0, 290.0, 0.5, 5.0], [320.0, 310.0, 0.5, 5.0], [300.0, 310.0, 0.5, 5.0]];
        let leg_a_p = vec![[300.0, 320.0, 0.5, 5.0], [320.0, 320.0, 0.5, 5.0], [320.0, 340.0, 0.5, 5.0], [300.0, 340.0, 0.5, 5.0]];
        let leg_a_c = vec![[300.0, 310.0, 0.5, 5.0], [320.0, 310.0, 0.5, 5.0], [320.0, 330.0, 0.5, 5.0], [300.0, 330.0, 0.5, 5.0]];
        let leg_b_p = vec![[300.0, 312.0, 0.5, 5.0], [320.0, 312.0, 0.5, 5.0], [320.0, 332.0, 0.5, 5.0], [300.0, 332.0, 0.5, 5.0]];
        let leg_b_c = vec![[300.0, 300.0, 0.5, 5.0], [320.0, 300.0, 0.5, 5.0], [320.0, 320.0, 0.5, 5.0], [300.0, 320.0, 0.5, 5.0]];

        let ba = cur_draws.len();
        let la = ba + 1;
        let lb = ba + 2;
        for (st, mesh, p, c) in [(10, 499, body_a_p, body_a_c), (11, 500, leg_a_p, leg_a_c), (11, 500, leg_b_p, leg_b_c)] {
            prev_info.push(info_for(st, mesh, &p));
            prev_draws.push(p);
            cur_info.push(info_for(st, mesh, &c));
            cur_draws.push(c);
        }

        let prev_refs: Vec<&[[f32; 4]]> = prev_draws.iter().map(|v| v.as_slice()).collect();
        let cur_refs: Vec<&[[f32; 4]]> = cur_draws.iter().map(|v| v.as_slice()).collect();
        let plan = plan_frame(&prev_info, &prev_refs, &cur_info, &cur_refs, W);
        assert!(!plan.cut);
        assert_eq!(plan.matches[ba], Some(ba));
        assert_eq!(plan.matches[la], Some(la), "legA must stay paired with its welded bodyA partner");
        assert_eq!(plan.matches[lb], Some(lb));
    }
}
