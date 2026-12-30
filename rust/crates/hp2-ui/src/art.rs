//! Our own drawings in place of the game's flat pictures (counters, life bars, map marks), made by
//! tools/icons/art.py after photos of the real things. Known by the hash of the picture's bytes on the disc, as the
//! renderer counts it (`hash_bytes` in hp2-gpu); a picture not listed here stays the game's.

use std::sync::OnceLock;

macro_rules! art {
    ($($name:literal $hash:literal)*) => {
        &[$(($hash, include_str!(concat!("../assets/art/", $name, ".svg")))),*]
    };
}

const ART: &[(u64, &str)] = art! {
    "remembrall" 0xbdecf60e173c8342
    "bean" 0x0668ae410997ae88
    "sickle" 0x539ec5e62279145e
    "house-points" 0xee1e92830ebe32e3
    "two-houses" 0x2683fd1c93dffccf
    "card-tray" 0x90db7ec45fe5a14e
    "card-pieces" 0x3b5bfcad69ae94dc
    "card-glow" 0x7187566f8b5e3b41
    "wizard" 0x473f8e0f7b280785
    "scar" 0xcf8d78e54c4ef5d9
    "tube" 0x9428cca4cb8e3eb4
    "tube-right" 0xccbf28e228532b6f
    "tube-left" 0x305f51f144ac1565
    "life" 0x3573d8266aacde20
    "life-end" 0x57b312b6866e8e79
    "foe" 0x494740627b89d000
    "foe-end" 0xbf3575165f66668a
    "arrows" 0x5645e1224e44c7d6
    "frame" 0x7e0d87e6efe9da23
    "box" 0xd486dbb4ef808df1
    "tick" 0x5a3b0269f4ae2207
    "blank-card" 0x3686679ae7d2f78a
    "held-card" 0x84c71cc8a489a172
    "card-border" 0x160ad90821f6b95a
    "star" 0x5812748daf082c85
    "little-harry" 0xad94306c66ee6f1b
    "snitch" 0x8bbf8f87aafc59bc
    "broom" 0xef672fbc3a6cf870
    "pitch" 0xee6552a0b4f8e803
    "disc-gryffindor" 0xa2c65ba7f3a8ee5f
    "disc-hufflepuff" 0xac68be00805b1c71
    "disc-ravenclaw" 0xf2ac118dcb3ca9e8
    "disc-slytherin" 0x8f7e0a06ab99aa90
    "shield-gryffindor" 0x6f66ddce6f110e82
    "shield-hufflepuff" 0x19499bce81688810
    "shield-ravenclaw" 0x14676211570f481b
    "shield-slytherin" 0xd571302679813f91
    "league-gryffindor" 0x0240111b546ac07e
    "league-hufflepuff" 0xea7c7f7ea86db92f
    "league-ravenclaw" 0x3f9642c7cf010b8d
    "league-slytherin" 0x2b76f53d035d63ed
    "record-gryffindor" 0x07e3a3c6190b3475
    "record-hufflepuff" 0x10ae0b59477fb879
    "record-ravenclaw" 0xecdcf6e0777e3491
    "record-slytherin" 0xa21e32d4ba7c81d3
    "hogwarts" 0x9ef42f7382044f4f
    "cup" 0x74a482a17639cca3
    "dumbledore" 0x1cf31f952250acab
    "hooch" 0xab2a12e3e4c7586a
    "clock" 0x3906836046cf5a39
    "clock-hand" 0x8395e2cc689456cc
    "ring" 0xf3cb48f798e88082
    "ring-glow" 0x81ba1683362efd33
    "ring-missed" 0xcb43d8c9fd8786df
    "ring-next" 0x9d33dcff940415ac
    "numbers" 0xfc206e643c55e33b
    "score" 0x5e4fcf6c8fc82c14
    "go" 0xd6394a72d4523545
    "start-1" 0x81290f7343b3d768
    "start-2" 0x52bb76deda8e3a62
    "start-3" 0x37ca3836eb1f7a3a
    "start-x" 0x431073df5b129d63
    "lap-1" 0x7c88edf1b5d59fe3
    "lap-2" 0xd96b860e8b789d05
    "of-2" 0xa0eb83221d561f22
    "first" 0x3170a14503142057
    "second" 0x368bc117e5b2dc8a
    "fred" 0x47cf32e8ef82fdaf
    "fred-lit" 0x1614a64efa377b8a
    "fred-glow" 0xf563374a67008a91
    "harry" 0xa18a2a7c33547859
    "harry-lit" 0x88784ba3204df38e
    "harry-glow" 0xf0b70e1125e5349d
    "foe-aragog" 0xd74f825b1b9e062b
    "foe-gargoyle" 0x26fe5792691e0c00
    "foe-gnome" 0xf48f86a1ad152097
    "foe-washer" 0x57ec1ad9c07d3e84
    "foe-basilisk" 0x419d91f3cf759b2f
    "foe-bookcase" 0xa945c412fc52bbae
    "foe-gytrash" 0x08246433d7b87e20
    "foe-bowtruckle" 0x2853f307e4090780
    "foe-willow" 0xa1ce2c3fed014a8b
    "racing-snitch" 0x25cf47ef76825158
    "snitch-trail" 0x35981aa4be941b51
    "snitch-trail-fast" 0x0019221f6e6640d9
    "pad-buttons" 0x55d67ef23b18b4a3
    "track-gryffindor" 0x488b7b75be49aac5
    "track-hufflepuff" 0xbd33dc22a12df3a3
    "track-ravenclaw" 0xc322b528e21a39a2
    "track-slytherin" 0x9a9bc696260ea8e1
    "seeker-gryffindor" 0x651b751dc0104c58
    "seeker-hufflepuff" 0x7cd45b6993dfe3ab
    "seeker-ravenclaw" 0x6f5c8640aca146fd
    "seeker-slytherin" 0x3966ddc885675ca6
};

/// Width, height and every level down to one pixel, RGBA with straight alpha.
type Drawing = (u32, u32, Vec<Vec<u8>>);

static DRAWN: [OnceLock<Option<Drawing>>; ART.len()] = [const { OnceLock::new() }; ART.len()];

fn drawn(i: usize) -> Option<&'static Drawing> {
    DRAWN[i]
        .get_or_init(|| {
            let svg = ART[i].1;
            let size = resvg::usvg::Tree::from_str(svg, &Default::default()).ok()?.size().to_int_size();
            // Drawn eight times as large as the game's; half of that is sharp up to 4K
            let (w, h) = (size.width() / 2, size.height() / 2);
            Some((w, h, levels(crate::hud::rasterize(svg, w, h)?, w as usize, h as usize)))
        })
        .as_ref()
}

pub fn redraw(hash: u64) -> Option<(u32, u32, &'static [Vec<u8>])> {
    let d = drawn(ART.iter().position(|a| a.0 == hash)?)?;
    Some((d.0, d.1, &d.2))
}

/// Draws them all on a thread of their own, or the first sight of each would hold a frame up.
pub fn redraw_ahead() {
    std::thread::spawn(|| (0..ART.len()).for_each(|i| _ = drawn(i)));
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
            assert!(levels[0].chunks_exact(4).any(|p| p[3] > 40), "{hash:#x} is empty");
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
