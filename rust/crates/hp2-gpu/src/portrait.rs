//! Harry's likeness for his medals, drawn from the game's own model in the player's copy. Drawn once, without the
//! graphics card.

use crate::geo::{self, Texture};
use std::collections::HashMap;
use std::path::Path;

type V3 = [f32; 3];

/// Each pixel is this many times this many points.
const FINE: usize = 3;
/// Each triangle's side is cut in this many, and the pieces set on a round surface.
const CUT: usize = 6;
/// Across the picture the light sees, for the shadows.
const SHADE: usize = 1024;
/// How far the eye is, in spans.
const AWAY: f32 = 3.2;
/// The pose of the game's own picture: degrees about y, x and z, the point in the middle, and how much is seen from
/// side to side.
const TURN: V3 = [-42.0, 3.0, -5.0];
const CENTRE: V3 = [0.01, 1.262, -0.04];
const SPAN: f32 = 0.405;
/// Behind him, from the top of the field outwards.
const BACK: [(f32, V3); 5] =
    [(0.0, [255.0, 248.0, 196.0]), (0.42, [255.0, 226.0, 160.0]), (0.7, [234.0, 164.0, 98.0]), (0.9, [158.0, 88.0, 42.0]), (1.0, [70.0, 34.0, 16.0])];
/// The dark line round him.
const INK: V3 = [28.0, 12.0, 6.0];

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V3) -> V3 {
    let k = 1.0 / dot(a, a).sqrt().max(1e-9);
    a.map(|v| v * k)
}
fn mix(w: V3, [a, b, c]: [V3; 3]) -> V3 {
    std::array::from_fn(|i| w[0] * a[i] + w[1] * b[i] + w[2] * c[i])
}
/// Degrees about y, x and z, in that order.
fn turned(v: V3, turn: V3) -> V3 {
    let [y, x, z] = turn.map(|d| d.to_radians().sin_cos());
    let v = [v[0] * y.1 + v[2] * y.0, v[1], v[2] * y.1 - v[0] * y.0];
    let v = [v[0], v[1] * x.1 - v[2] * x.0, v[1] * x.0 + v[2] * x.1];
    [v[0] * z.1 - v[1] * z.0, v[0] * z.0 + v[1] * z.1, v[2]]
}

/// What a point of the picture shows.
#[derive(Clone, Copy, Default)]
struct Spot {
    /// One over the distance; 0 where there is nothing.
    near: f32,
    at: V3,
    normal: V3,
    color: V3,
    /// 0 cloth, 1 skin, 2 hair, 3 spectacles, 4 eyes
    kind: u8,
}

/// Each point of an `n` x `n` picture in a triangle of (across, down, nearness), with its three weights and nearness.
fn fill(n: usize, [a, b, c]: [V3; 3], mut put: impl FnMut(usize, V3, f32)) {
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-9 {
        return;
    }
    let range = |k: usize| (a[k].min(b[k]).min(c[k]).max(0.0) as usize)..(a[k].max(b[k]).max(c[k]).ceil().clamp(0.0, n as f32) as usize);
    for y in range(1) {
        for x in range(0) {
            let edge = |p: V3, q: V3| ((q[0] - p[0]) * (y as f32 + 0.5 - p[1]) - (q[1] - p[1]) * (x as f32 + 0.5 - p[0])) / area;
            let w = [edge(b, c), edge(c, a), edge(a, b)];
            if w.iter().all(|w| *w >= -1e-4) {
                put(y * n + x, w, dot(w, [a[2], b[2], c[2]]));
            }
        }
    }
}

/// The whole field of a medal, `side` x `side`, opaque RGBA; `None` without the model.
pub fn draw(game: &Path, side: usize) -> Option<Vec<u8>> {
    let geo = geo::parse(&std::fs::read(game.join("HaryQuid.geo")).ok()?)?;
    let n = side * FINE;
    let place = |p: V3| turned(std::array::from_fn(|i| (p[i] - CENTRE[i]) / SPAN), TURN);
    let seen = |p: V3| {
        let near = AWAY / (AWAY + p[2]);
        [(0.5 + p[0] * near) * n as f32, (0.5 - p[1] * near) * n as f32, near]
    };
    let key = unit([0.75, 0.5, -0.8]);
    let across = unit([key[2], 0.0, -key[0]]);
    let up = [across[1] * key[2] - across[2] * key[1], across[2] * key[0] - across[0] * key[2], across[0] * key[1] - across[1] * key[0]];
    let lit = |p: V3| [(0.5 + dot(p, across) / 2.0) * SHADE as f32, (0.5 + dot(p, up) / 2.0) * SHADE as f32, dot(p, key)];

    let cloths: Vec<Texture> = geo.textures.iter().map(cleaned).collect();
    let mut spots = vec![Spot::default(); n * n];
    let mut shade = vec![f32::MIN; SHADE * SHADE];
    for m in &geo.models {
        let kind = match m.name.as_str() {
            s if s.starts_with("HQ1_HEAD") => 1,
            s if s.starts_with("HAIR") => 2,
            s if s.starts_with("SPECS") => 3,
            s if s.starts_with("EYE") => 4,
            s if s.starts_with("BODY_14") || s.starts_with("Q_CLOAK") => 0,
            _ => continue,
        };
        // Points at one place are one point, or the round pieces would come apart at the seams
        let spot = |p: V3| p.map(|v| (v * 4000.0).round() as i32);
        let mut round: HashMap<[i32; 3], V3> = HashMap::new();
        for v in &m.vertices {
            let sum = round.entry(spot(v.pos)).or_default();
            (0..3).for_each(|i| sum[i] += v.normal[i]);
        }
        for s in &m.strips {
            let cloth = s.texture.and_then(|t| cloths.get(t));
            for t in &s.triangles {
                let t = t.map(|i| &m.vertices[i as usize]);
                let at = t.map(|v| place(v.pos));
                let normals = t.map(|v| turned(unit(round[&spot(v.pos)]), TURN));
                let point = |w: V3| {
                    let flat = mix(w, at);
                    let on = |k: usize| {
                        let off = dot(std::array::from_fn(|i| flat[i] - at[k][i]), normals[k]);
                        std::array::from_fn(|i| flat[i] - off * normals[k][i])
                    };
                    let curved = mix(w, [on(0), on(1), on(2)]);
                    let much = if kind >= 3 { 0.4 } else { 0.7 };
                    let uv: [f32; 2] = std::array::from_fn(|i| w[0] * t[0].uv[i] + w[1] * t[1].uv[i] + w[2] * t[2].uv[i]);
                    (std::array::from_fn(|i| flat[i] + (curved[i] - flat[i]) * much), unit(mix(w, normals)), uv)
                };
                let grid = |i: usize, j: usize| point([i as f32, j as f32, (CUT - i - j) as f32].map(|v| v / CUT as f32));
                for i in 0..CUT {
                    for j in 0..CUT - i {
                        let mut pieces = vec![[grid(i, j), grid(i + 1, j), grid(i, j + 1)]];
                        if i + j + 1 < CUT {
                            pieces.push([grid(i + 1, j), grid(i + 1, j + 1), grid(i, j + 1)]);
                        }
                        for p in pieces {
                            let texel = |w: V3| {
                                let uv = |i: usize| w[0] * p[0].2[i] + w[1] * p[1].2[i] + w[2] * p[2].2[i];
                                cloth.map_or([1.0; 4], |c| sample(c, uv(0), uv(1)))
                            };
                            fill(SHADE, p.map(|p| lit(p.0)), |i, w, near| {
                                if near > shade[i] && texel(w)[3] >= 0.5 {
                                    shade[i] = near;
                                }
                            });
                            let corners = p.map(|p| seen(p.0));
                            fill(n, corners, |i, w, near| {
                                if near <= spots[i].near {
                                    return;
                                }
                                let w = std::array::from_fn(|i| w[i] * corners[i][2] / near);
                                let c = texel(w);
                                if c[3] >= 0.5 {
                                    let (at, normal) = (mix(w, p.map(|p| p.0)), unit(mix(w, p.map(|p| p.1))));
                                    spots[i] = Spot { near, at, normal, color: [c[0], c[1], c[2]], kind };
                                }
                            });
                        }
                    }
                }
            }
        }
    }

    // How much of the main light comes to a point, soft at the shadow's edge
    let sun = |p: V3| {
        let [x, y, near] = lit(p);
        let open = |dx: i32, dy: i32| {
            let (x, y) = (x as i32 + dx * 3, y as i32 + dy * 3);
            let inside = (0..SHADE as i32).contains(&x) && (0..SHADE as i32).contains(&y);
            !inside || shade[y as usize * SHADE + x as usize] < near + 0.02
        };
        (-3..=3).flat_map(|y| (-3..=3).map(move |x| (x, y))).filter(|(x, y)| open(*x, *y)).count() as f32 / 49.0
    };
    let ink = |p: &Spot| -> V3 {
        let nm = if p.normal[2] > 0.0 { p.normal.map(|v| -v) } else { p.normal };
        let to = |l: V3| dot(nm, unit(l));
        let soft = |v: f32, wrap: f32| ((v + wrap) / (1.0 + wrap)).max(0.0);
        let shadow = 0.25 + 0.75 * sun(p.at);
        let half = unit([key[0], key[1], key[2] - 1.0]);
        // Skin lets light through, so its shadows are red and soft; hair shines
        let (wrap, shine, sharp) = match p.kind { 1 => (0.35, 0.10, 14.0), 2 => (0.25, 0.30, 22.0), 3 => (0.5, 0.5, 60.0), 4 => (0.6, 0.0, 1.0), _ => (0.2, 0.04, 10.0) };
        let warm = soft(to(key), wrap) * shadow;
        let fill = soft(to([-0.9, 0.1, -0.7]), 0.4);
        let rim = (1.0 + nm[2]).clamp(0.0, 1.0).powi(3) * soft(to([-0.8, 0.5, 0.4]), 0.2);
        let gloss = shine * to(half).max(0.0).powf(sharp) * shadow;
        // The window every painted eye has in it
        let glint = if p.kind == 4 { 1.6 * to([0.25, 0.42, -1.0]).max(0.0).powf(260.0) } else { 0.0 };
        let bleed = if p.kind == 1 { 0.10 * (1.0 - warm).max(0.0) } else { 0.0 };
        let lights = [warm * 1.02 + fill * 0.24 + 0.20 + bleed, warm * 0.95 + fill * 0.25 + 0.17, warm * 0.86 + fill * 0.28 + 0.18];
        let gain = match p.kind { 2 => 1.05, 0 => 0.95, _ => 1.0 };
        std::array::from_fn(|i| {
            let v = p.color[i].powf(1.5) * lights[i] * gain * 1.5 + glint + gloss * [1.0, 0.86, 0.66][i] * 0.6 + rim * 0.35 * [1.0, 0.8, 0.55][i];
            // A soft shoulder instead of burnt lights
            let v = (v / (1.0 + 0.2 * v)).powf(1.0 / 1.5).clamp(0.0, 1.0);
            v + (v * v * (3.0 - 2.0 * v) - v) * 0.5
        })
    };
    if spots.iter().all(|p| p.near == 0.0) {
        return None;
    }
    // Colour and cover of each pixel
    let him: Vec<[f32; 4]> = (0..side * side)
        .map(|i| {
            let mut sum = [0f32; 4];
            for k in 0..FINE * FINE {
                let p = &spots[(i / side * FINE + k / FINE) * n + i % side * FINE + k % FINE];
                if p.near > 0.0 {
                    let c = ink(p);
                    (0..3).for_each(|i| sum[i] += c[i]);
                    sum[3] += 1.0;
                }
            }
            sum.map(|v| v / (FINE * FINE) as f32)
        })
        .collect();
    let thick = side as f32 / 110.0;
    let reach = thick.ceil() as i32 + 1;
    let line = |i: usize| {
        let (x, y) = ((i % side) as i32, (i / side) as i32);
        let near = (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy))).filter(|(dx, dy)| {
            (0..side as i32).contains(&(x + dx)) && (0..side as i32).contains(&(y + dy))
        });
        near.map(|(dx, dy)| him[(y + dy) as usize * side + (x + dx) as usize][3] * (thick + 0.5 - (dx as f32).hypot(dy as f32)).clamp(0.0, 1.0))
            .fold(0.0, f32::max)
    };
    let mut out = Vec::with_capacity(side * side * 4);
    for (i, him) in him.iter().enumerate() {
        let (x, y) = ((i % side) as f32 / side as f32, (i / side) as f32 / side as f32);
        let far = ((x - 0.45).hypot(y) / 1.05).min(1.0);
        let k = BACK.iter().position(|b| b.0 >= far).unwrap_or(BACK.len() - 1).max(1);
        let ((from, a), (to, b)) = (BACK[k - 1], BACK[k]);
        let (part, line) = ((far - from) / (to - from), line(i));
        let color = std::array::from_fn::<f32, 3, _>(|c| {
            let back = a[c] + (b[c] - a[c]) * part;
            (back + (INK[c] - back) * line) * (1.0 - him[3]) + him[c] * 255.0
        });
        out.extend(color.map(|v| v.round() as u8));
        out.push(255);
    }
    Some(out)
}

/// The blocks of the disc's compression smoothed away, what is drawn on the cloth kept: each texel is the mean of
/// those round it that are like it.
fn cleaned(t: &Texture) -> Texture {
    let (w, h) = (t.width as i64, t.height as i64);
    let at = |x: i64, y: i64| (y.rem_euclid(h) * w + x.rem_euclid(w)) as usize * 4;
    let mut pixels = t.pixels.clone();
    for y in 0..h {
        for x in 0..w {
            let me = &t.pixels[at(x, y)..][..4];
            let mut sum = [0f32; 4];
            for (dx, dy) in (-3..=3).flat_map(|dy| (-3..=3).map(move |dx| (dx, dy))) {
                let it = &t.pixels[at(x + dx, y + dy)..][..4];
                let unlike: f32 = (0..4).map(|c| (it[c] as f32 - me[c] as f32).powi(2)).sum();
                let k = (-((dx * dx + dy * dy) as f32) / 5.0 - unlike / 900.0).exp();
                (0..3).for_each(|c| sum[c] += it[c] as f32 * k);
                sum[3] += k;
            }
            let to = at(x, y);
            (0..3).for_each(|c| pixels[to + c] = (sum[c] / sum[3]).round() as u8);
        }
    }
    Texture { pixels, name: t.name.clone(), ..*t }
}

/// Between the texels along a curve and not a line, so a texel is not seen as a square.
fn sample(t: &Texture, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (t.width as i64, t.height as i64);
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let weights = |f: f32| {
        let (g, f2, f3) = (1.0 - f, f * f, f * f * f);
        [g * g * g / 6.0, (3.0 * f3 - 6.0 * f2 + 4.0) / 6.0, (-3.0 * f3 + 3.0 * f2 + 3.0 * f + 1.0) / 6.0, f3 / 6.0]
    };
    let (wx, wy) = (weights(x - x.floor()), weights(y - y.floor()));
    let mut out = [0.0; 4];
    for (j, i) in (0..4).flat_map(|j| (0..4).map(move |i| (j, i))) {
        let at = (y.floor() as i64 + j as i64 - 1).rem_euclid(h) * w + (x.floor() as i64 + i as i64 - 1).rem_euclid(w);
        for (o, p) in out.iter_mut().zip(&t.pixels[at as usize * 4..]) {
            *o += *p as f32 / 255.0 * wx[i] * wy[j];
        }
    }
    out
}
