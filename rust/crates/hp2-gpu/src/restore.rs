//! The game's small painted pictures at four times their size, by a small neural network: Real-ESRGAN's
//! `realesr-general-x4v3` (Xintao Wang, BSD 3-Clause, LICENSES/), whose weights come with the port. The pictures are
//! the player's copy's. It runs on the processor, once for each picture.

use crate::geo;
use std::path::Path;

/// Half floats. For each layer the weights (place in the 3 x 3, channel from, channel to), what is added, and but
/// for the last layer the slope below zero of each channel.
const WEIGHTS: &[u8] = include_bytes!("../assets/realesr-general-x4v3.f16");
const WIDE: usize = 64;
const LAYERS: usize = 34;
const LARGER: usize = 4;

/// A texture of one of the game's files: width, height and pixels, RGBA with premultiplied alpha.
pub fn picture(game: &Path, file: &str, texture: &str) -> Option<(usize, usize, Vec<u8>)> {
    let t = geo::find_texture(&std::fs::read(game.join(file)).ok()?, texture)?;
    let (w, h) = (t.width as usize, t.height as usize);
    // The alpha goes through as a picture of its own
    let alpha: Vec<[f32; 3]> = t.pixels.chunks_exact(4).map(|p| [p[3] as f32 / 255.0; 3]).collect();
    let (color, alpha) = std::thread::scope(|s| {
        let alpha = s.spawn(|| enlarged(&alpha, w, h));
        (enlarged(&filled(&t.pixels, w, h), w, h), alpha.join())
    });
    let pixel = |(c, a): (&[f32; 3], &[f32; 3])| {
        let a = (a.iter().sum::<f32>() / 3.0).clamp(0.0, 1.0);
        let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * a * 255.0).round() as u8);
        [r, g, b, (a * 255.0).round() as u8]
    };
    Some((w * LARGER, h * LARGER, color.iter().zip(&alpha.ok()?).flat_map(pixel).collect()))
}

/// The colours, with those beside them where the picture is clear.
fn filled(pixels: &[u8], w: usize, h: usize) -> Vec<[f32; 3]> {
    let mut all: Vec<Option<[f32; 3]>> =
        pixels.chunks_exact(4).map(|p| (p[3] > 5).then(|| [p[0], p[1], p[2]].map(|v| v as f32 / 255.0))).collect();
    // As far as the network sees much of
    for _ in 0..12 {
        let from = all.clone();
        for (i, to) in all.iter_mut().enumerate().filter(|p| p.1.is_none()) {
            let (x, y) = (i % w, i / w);
            let beside = [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)];
            let near: Vec<[f32; 3]> = beside.iter().filter(|b| b.0).filter_map(|b| from[b.1]).collect();
            if !near.is_empty() {
                *to = Some(std::array::from_fn(|c| near.iter().map(|n| n[c]).sum::<f32>() / near.len() as f32));
            }
        }
    }
    all.into_iter().map(|p| p.unwrap_or_default()).collect()
}

fn half(b: &[u8]) -> f32 {
    let v = u16::from_le_bytes([b[0], b[1]]) as u32;
    let (sign, exp, frac) = ((v & 0x8000) << 16, v >> 10 & 31, v & 1023);
    if exp == 0 {
        return f32::from_bits(sign | (frac as f32 / (1 << 24) as f32).to_bits());
    }
    f32::from_bits(sign | (exp + 112) << 23 | frac << 13)
}

fn enlarged(picture: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    let mut weights = WEIGHTS.chunks_exact(2).map(half);
    let mut take = |n: usize| weights.by_ref().take(n).collect::<Vec<f32>>();
    let mut x = picture.as_flattened().to_vec();
    let mut from = 3;
    for layer in 0..LAYERS {
        let to = if layer + 1 < LAYERS { WIDE } else { 3 * LARGER * LARGER };
        let (k, add) = (take(9 * from * to), take(to));
        x = convolved(&x, w, h, from, &k, &add);
        if layer + 1 < LAYERS {
            let slopes = take(to);
            x.chunks_exact_mut(to).for_each(|p| p.iter_mut().zip(&slopes).filter(|v| *v.0 < 0.0).for_each(|(v, s)| *v *= s));
        }
        from = to;
    }
    // Each point's 48 are its 4 x 4 larger ones, as what to add to it
    let mut out = Vec::with_capacity(w * h * LARGER * LARGER);
    for y in 0..h * LARGER {
        for px in 0..w * LARGER {
            let i = y / LARGER * w + px / LARGER;
            let part = y % LARGER * LARGER + px % LARGER;
            out.push(std::array::from_fn(|c| picture[i][c] + x[i * from + c * LARGER * LARGER + part]));
        }
    }
    out
}

/// 3 x 3, with nothing round the picture.
fn convolved(x: &[f32], w: usize, h: usize, from: usize, k: &[f32], add: &[f32]) -> Vec<f32> {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: the processor has it.
        return unsafe { convolved_avx2(x, w, h, from, k, add) };
    }
    convolve(x, w, h, from, k, add)
}

/// The same, for the compiler to make use of the wider registers.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn convolved_avx2(x: &[f32], w: usize, h: usize, from: usize, k: &[f32], add: &[f32]) -> Vec<f32> {
    convolve(x, w, h, from, k, add)
}

#[inline(always)]
fn convolve(x: &[f32], w: usize, h: usize, from: usize, k: &[f32], add: &[f32]) -> Vec<f32> {
    let to = add.len();
    let mut out = Vec::with_capacity(w * h * to);
    for i in 0..w * h {
        let mut sum = [0f32; WIDE];
        sum[..to].copy_from_slice(add);
        for (place, k) in k.chunks_exact(from * to).enumerate() {
            let (cx, cy) = (i % w + place % 3, i / w + place / 3);
            if cx == 0 || cy == 0 || cx > w || cy > h {
                continue;
            }
            let at = ((cy - 1) * w + cx - 1) * from;
            for (v, k) in x[at..at + from].iter().zip(k.chunks_exact(to)) {
                sum[..to].iter_mut().zip(k).for_each(|(s, k)| *s += v * k);
            }
        }
        out.extend_from_slice(&sum[..to]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_picture_stays_plain_and_every_weight_has_its_place() {
        let count = |from: usize, to: usize| 9 * from * to + to;
        assert_eq!(WEIGHTS.len(), 2 * (count(3, 64) + 64 + 32 * (count(64, 64) + 64) + count(64, 48)));
        assert_eq!([half(&[0, 0x3C]), half(&[0, 0xC1]), half(&[1, 0])], [1.0, -2.5, 1.0 / 16777216.0]);
        let large = enlarged(&[[0.5, 0.25, 0.75]; 24 * 24], 24, 24);
        assert_eq!(large.len(), 96 * 96);
        let middle = large[48 * 96 + 48];
        assert!(middle.iter().zip([0.5, 0.25, 0.75]).all(|(a, b)| (a - b).abs() < 0.04), "{middle:?}");
    }
}
