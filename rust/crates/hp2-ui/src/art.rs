//! Our own drawings in place of the game's flat pictures (counters, life bars, map marks), made by
//! tools/icons/art.py after photos of the real things. Known by the hash of the picture's bytes on the disc, as the
//! renderer counts it (`hash_bytes` in hp2-gpu); a picture not listed here stays the game's.

macro_rules! art {
    ($($name:literal $hash:literal)*) => {
        &[$(($hash, include_str!(concat!("../assets/art/", $name, ".svg")))),*]
    };
}

const ART: &[(u64, &str)] = art! {
    "remembrall" 0xbdecf60e173c8342
};

/// Width, height and every level down to one pixel, RGBA with straight alpha.
pub fn redraw(hash: u64) -> Option<(u32, u32, Vec<Vec<u8>>)> {
    let svg = ART.iter().find(|a| a.0 == hash)?.1;
    let size = resvg::usvg::Tree::from_str(svg, &Default::default()).ok()?.size().to_int_size();
    let (w, h) = (size.width(), size.height());
    Some((w, h, levels(crate::hud::rasterize(svg, w, h)?, w as usize, h as usize)))
}

/// From premultiplied pixels. Clear ones take the colour beside them (that of the next smaller level), or the
/// edges would blend towards black.
fn levels(top: Vec<u8>, w: usize, h: usize) -> Vec<Vec<u8>> {
    let mut all = vec![(w, h, top.into_iter().map(f32::from).collect::<Vec<_>>())];
    while let Some((w, h, from)) = all.last().filter(|l| l.0 > 1 || l.1 > 1) {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut to = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let (x2, y2) = ((2 * x + 1).min(w - 1), (2 * y + 1).min(h - 1));
                let (x, y) = ((2 * x).min(w - 1), (2 * y).min(h - 1));
                for c in 0..4 {
                    to.push([(x, y), (x2, y), (x, y2), (x2, y2)].map(|(x, y)| from[(y * w + x) * 4 + c]).iter().sum::<f32>() / 4.0);
                }
            }
        }
        all.push((nw, nh, to));
    }
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut smaller: Option<(usize, usize, Vec<u8>)> = None;
    for (w, h, px) in all.into_iter().rev() {
        let mut level = Vec::with_capacity(px.len());
        for (i, p) in px.chunks_exact(4).enumerate() {
            if p[3] >= 0.5 {
                level.extend([0, 1, 2].map(|c| (p[c] * 255.0 / p[3]).round() as u8));
            } else if let Some((sw, sh, s)) = &smaller {
                let at = ((i / w / 2).min(sh - 1) * sw + (i % w / 2).min(sw - 1)) * 4;
                level.extend(&s[at..at + 3]);
            } else {
                level.extend([0; 3]);
            }
            level.push(p[3].round() as u8);
        }
        out.push(level.clone());
        smaller = Some((w, h, level));
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_draws_and_stands_for_one_picture() {
        let mut seen = std::collections::HashSet::new();
        for (hash, svg) in ART {
            assert!(seen.insert(hash), "{hash:#x} twice");
            let (w, h, levels) = redraw(*hash).unwrap_or_else(|| panic!("{}", &svg[..80]));
            assert!(w.is_power_of_two() && h.is_power_of_two(), "{w} x {h}");
            assert_eq!(levels[0].len(), (w * h * 4) as usize);
            assert_eq!(levels.last().unwrap().len(), 4);
            assert!(levels[0].chunks_exact(4).any(|p| p[3] > 100), "{hash:#x} is empty");
        }
    }

    #[test]
    fn clear_pixels_take_the_colour_beside_them() {
        // One red pixel of half alpha, the rest clear
        let mut px = vec![0; 4 * 4 * 4];
        px[..4].copy_from_slice(&[128, 0, 0, 128]);
        let l = levels(px, 4, 4);
        assert_eq!(l.len(), 3);
        assert_eq!(l[0][..8], [255, 0, 0, 128, 255, 0, 0, 0]);
        assert_eq!(l[1][3], 32);
    }
}
