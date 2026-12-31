//! Our own drawings in place of the game's flat pictures (counters, life bars, map marks), made by
//! tools/icons after photos of the real things. The foes and people stay the game's, only sharper. Known by the hash
//! of the picture's bytes on the disc, as the
//! renderer counts it (`hash_bytes` in hp2-gpu); a picture not listed here stays the game's.

use std::sync::OnceLock;

macro_rules! art {
    ($($name:literal $hash:literal)* in relief: $($solid:literal $its:literal)*) => {
        &[
            $(($hash, include_bytes!(concat!("../assets/art/", $name, ".svg")) as &[u8]),)*
            $(($its, include_bytes!(concat!("../assets/art/", $solid, ".png")) as &[u8])),*
        ]
    };
}

const ART: &[(u64, &[u8])] = art! {
    "bean" 0x0668ae410997ae88
    "house-points" 0xee1e92830ebe32e3
    "two-houses" 0x2683fd1c93dffccf
    "card-tray" 0x90db7ec45fe5a14e
    "card-pieces" 0x3b5bfcad69ae94dc
    "card-glow" 0x7187566f8b5e3b41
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
    "card-border" 0x160ad90821f6b95a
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
    "clock-hand" 0x8395e2cc689456cc
    "ring-glow" 0x81ba1683362efd33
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
    // solid things, by tools/icons/relief
    in relief:
    "broom" 0xef672fbc3a6cf870
    "clock" 0x3906836046cf5a39
    "cup" 0x74a482a17639cca3
    "held-card" 0x84c71cc8a489a172
    "pitch" 0xee6552a0b4f8e803
    "racing-snitch" 0x25cf47ef76825158
    "remembrall" 0xbdecf60e173c8342
    "ring" 0xf3cb48f798e88082
    "ring-missed" 0xcb43d8c9fd8786df
    "ring-next" 0x9d33dcff940415ac
    "sickle" 0x539ec5e62279145e
    "snitch" 0x8bbf8f87aafc59bc
    "star" 0x5812748daf082c85
};

/// The game's own pictures of foes and people, made larger from the player's copy: hash, file, texture.
const RESTORED: &[(u64, &str, &str)] = &[
    (0x473f8e0f7b280785, "panel.geo", "wizard"),
    (0xad94306c66ee6f1b, "invent.geo", "harry_mapicon_SG"),
    (0xd74f825b1b9e062b, "AraArena.geo", "BossBar_Icon_Aragog"),
    (0x26fe5792691e0c00, "Avivors.geo", "BossBar_Icon_Gargoyle"),
    (0xf48f86a1ad152097, "Burrow.geo", "BossBar_Icon_Gnome"),
    (0x57ec1ad9c07d3e84, "Burrow.geo", "BossBar_Icon_Washer"),
    (0x419d91f3cf759b2f, "ChambOfS_Night.geo", "BossBar_Icon_Basilisk"),
    (0xa945c412fc52bbae, "Library.geo", "BossBar_Icon_Bookcase"),
    (0x08246433d7b87e20, "WImpArea.geo", "BossBar_Icon_Gytrash"),
    (0x2853f307e4090780, "WImpArea.geo", "BossBar_Icon_Bowtruckle"),
    (0xa1ce2c3fed014a8b, "Whomping.geo", "BossBar_Icon_Wwillow"),
    (0x1cf31f952250acab, "inv_records.geo", "Dumbledore"),
    (0xab2a12e3e4c7586a, "inv_records.geo", "Hooch"),
];

/// Harry as a seeker goes into our medals, drawn from the game's model: the medal, the middle of its field and its
/// radius, in parts of its side.
const MEDALS: &[(u64, f32, f32, f32)] = &[(0xa2c65ba7f3a8ee5f, 0.5, 0.492, 0.2565), (0x651b751dc0104c58, 0.5, 0.5, 0.289)];

/// What is made from the player's copy.
pub struct Restore {
    /// One of the game's textures larger, by file and name: width, height, premultiplied RGBA.
    #[allow(clippy::type_complexity)]
    pub picture: Box<dyn Fn(&str, &str) -> Option<(usize, usize, Vec<u8>)> + Send + Sync>,
    /// Harry's likeness, the whole square field of a medal, so many pixels wide: opaque RGBA.
    pub harry: Box<dyn Fn(usize) -> Option<Vec<u8>> + Send + Sync>,
}

static RESTORE: OnceLock<Restore> = OnceLock::new();

/// Width, height and every level down to one pixel, RGBA with straight alpha.
type Drawing = (u32, u32, Vec<Vec<u8>>);

static DRAWN: [OnceLock<Option<Drawing>>; ART.len() + RESTORED.len()] =
    [const { OnceLock::new() }; ART.len() + RESTORED.len()];

fn drawn(i: usize) -> Option<&'static Drawing> {
    DRAWN[i]
        .get_or_init(|| {
            if let Some((_, file, texture)) = i.checked_sub(ART.len()).map(|i| RESTORED[i]) {
                let (w, h, picture) = (RESTORE.get()?.picture)(file, texture)?;
                return Some((w as u32, h as u32, levels(picture, w, h)));
            }
            let (hash, art) = ART[i];
            if art.starts_with(b"\x89PNG") {
                let p = resvg::tiny_skia::Pixmap::decode_png(art).ok()?;
                let picture = p.pixels().iter().flat_map(|c| {
                    let c = c.demultiply();
                    [c.red(), c.green(), c.blue(), c.alpha()]
                });
                return Some((p.width(), p.height(), levels(picture.collect(), p.width() as usize, p.height() as usize)));
            }
            let svg = std::str::from_utf8(art).ok()?;
            let size = resvg::usvg::Tree::from_str(svg, &Default::default()).ok()?.size().to_int_size();
            // Drawn eight times as large as the game's; half of that is sharp up to 4K
            let (w, h) = (size.width() / 2, size.height() / 2);
            let mut picture = crate::hud::rasterize(svg, w, h)?;
            if let Some((_, x, y, r)) = MEDALS.iter().find(|m| m.0 == hash) {
                let side = (2.0 * r * w as f32).ceil() as usize;
                inlay(&mut picture, w as usize, (*x, *y, *r), &(RESTORE.get()?.harry)(side)?, side);
            }
            Some((w, h, levels(picture, w as usize, h as usize)))
        })
        .as_ref()
}

pub fn redraw(hash: u64) -> Option<(u32, u32, &'static [Vec<u8>])> {
    let d = drawn(ART.iter().map(|a| a.0).chain(RESTORED.iter().map(|r| r.0)).position(|h| h == hash)?)?;
    Some((d.0, d.1, &d.2))
}

/// Draws them all on a thread of their own, or the first sight of each would hold a frame up.
pub fn redraw_ahead(restore: Restore) {
    _ = RESTORE.set(restore);
    std::thread::spawn(|| (0..DRAWN.len()).rev().for_each(|i| _ = drawn(i)));
}

/// Puts the round middle of a square picture, `w` pixels wide, into a medal.
fn inlay(medal: &mut [u8], side: usize, (cx, cy, r): (f32, f32, f32), from: &[u8], w: usize) {
    for (i, to) in medal.chunks_exact_mut(4).enumerate() {
        let (x, y) = (((i % side) as f32 + 0.5) / side as f32 - cx, ((i / side) as f32 + 0.5) / side as f32 - cy);
        let much = ((r - x.hypot(y)) * side as f32 + 0.5).clamp(0.0, 1.0);
        if much == 0.0 {
            continue;
        }
        let [u, v] = [x, y].map(|d| ((0.5 + d / r / 2.0) * w as f32 - 0.5).clamp(0.0, w as f32 - 1.001));
        let at = (v as usize * w + u as usize) * 4;
        let (fu, fv) = (u.fract(), v.fract());
        for (c, to) in to.iter_mut().enumerate() {
            let p = |o: usize| from[at + o + c] as f32;
            let row = |o: usize| p(o) * (1.0 - fu) + p(o + 4) * fu;
            let new = row(0) * (1.0 - fv) + row(w * 4) * fv;
            *to = (*to as f32 + (new - *to as f32) * much).round() as u8;
        }
    }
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
        // A grey square for each of the game's
        _ = RESTORE.set(Restore { picture: Box::new(|_, _| Some((8, 8, vec![128; 8 * 8 * 4]))), harry: Box::new(|n| Some(vec![128; n * n * 4])) });
        let mut seen = std::collections::HashSet::new();
        for hash in ART.iter().map(|a| a.0).chain(RESTORED.iter().map(|r| r.0)) {
            assert!(seen.insert(hash), "{hash:#x} twice");
            let (w, h, levels) = redraw(hash).unwrap_or_else(|| panic!("{hash:#x}"));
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

    /// Writes every picture to `HP2_RESTORED`, `hash.rgba`.
    #[test]
    #[ignore = "needs the game's files"]
    fn restore_all() {
        let Ok(dir) = std::env::var("HP2_RESTORED") else { return };
        let game = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game");
        let from = game.clone();
        _ = RESTORE.set(Restore {
            picture: Box::new(move |file, texture| hp2_gpu::restore::picture(&from, file, texture)),
            harry: Box::new(move |side| hp2_gpu::portrait::draw(&game, side)),
        });
        let start = std::time::Instant::now();
        for hash in ART.iter().map(|a| a.0).chain(RESTORED.iter().map(|r| r.0)) {
            let (_, _, levels) = redraw(hash).unwrap_or_else(|| panic!("no {hash:#x}"));
            std::fs::write(format!("{dir}/{hash:016x}.rgba"), &levels[0]).unwrap();
        }
        println!("all in {:?}", start.elapsed());
    }
}
