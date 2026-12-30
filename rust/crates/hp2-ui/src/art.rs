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

/// Those with someone from the game in them. The drawing is what is behind; the likeness comes from the game's model.
const LIVING: &[(u64, &str, Within)] = &[
    (0xd74f825b1b9e062b, "aragog", Within::Frame(false)),
    (0x26fe5792691e0c00, "gargoyle", Within::Frame(false)),
    (0xf48f86a1ad152097, "gnome", Within::Frame(false)),
    (0x57ec1ad9c07d3e84, "washer", Within::Frame(false)),
    (0x419d91f3cf759b2f, "basilisk", Within::Frame(false)),
    (0xa945c412fc52bbae, "bookcase", Within::Frame(true)),
    (0x08246433d7b87e20, "gytrash", Within::Frame(false)),
    (0x2853f307e4090780, "bowtruckle", Within::Frame(false)),
    (0xa1ce2c3fed014a8b, "willow", Within::Frame(true)),
    (0x1cf31f952250acab, "dumbledore", Within::Hoop(0.484, 0.48, 0.322)),
    (0xab2a12e3e4c7586a, "hooch", Within::Hoop(0.484, 0.48, 0.322)),
    (0xa2c65ba7f3a8ee5f, "seeker", Within::Hoop(0.5, 0.492, 0.236)),
    (0x651b751dc0104c58, "seeker", Within::Hoop(0.5, 0.5, 0.364)),
    (0xad94306c66ee6f1b, "harry", Within::Nothing([0.0; 3])),
    (0x473f8e0f7b280785, "wizard", Within::Nothing([244.0, 236.0, 52.0])),
];

/// Where in the picture the likeness is, in parts of its side.
#[derive(Clone, Copy)]
enum Within {
    /// All over what the drawing covers, and what may stand out of it: at the right and below, or on every side.
    Frame(bool),
    /// In a circle: its middle and radius.
    Hoop(f32, f32, f32),
    /// No frame, but an edge of this colour.
    Nothing([f32; 3]),
}

/// Draws one of the game's own by name at a size: all of it, and what of it may stand out of a frame.
pub type Likeness = Box<dyn Fn(&str, usize) -> Option<[Vec<u8>; 2]> + Send + Sync>;

static LIKENESS: OnceLock<Likeness> = OnceLock::new();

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
            let mut picture = crate::hud::rasterize(svg, w, h)?;
            if let Some((_, name, within)) = LIVING.iter().find(|l| l.0 == ART[i].0) {
                picture = peopled(picture, w as usize, name, *within)?;
            }
            Some((w, h, levels(picture, w as usize, h as usize)))
        })
        .as_ref()
}

pub fn redraw(hash: u64) -> Option<(u32, u32, &'static [Vec<u8>])> {
    let d = drawn(ART.iter().position(|a| a.0 == hash)?)?;
    Some((d.0, d.1, &d.2))
}

/// Draws them all on a thread of their own, or the first sight of each would hold a frame up.
pub fn redraw_ahead(likeness: Likeness) {
    _ = LIKENESS.set(likeness);
    std::thread::spawn(|| (0..ART.len()).for_each(|i| _ = drawn(i)));
}

/// `a` over `b`, both premultiplied, `a` only so much.
fn over(b: &mut [u8], a: [f32; 4], much: f32) {
    let clear = 1.0 - a[3] / 255.0 * much;
    b.iter_mut().zip(a).for_each(|(b, a)| *b = (a * much + *b as f32 * clear).round().min(255.0) as u8);
}

/// Puts someone into a drawing; `None` when the game's files have no such model.
fn peopled(mut picture: Vec<u8>, side: usize, name: &str, within: Within) -> Option<Vec<u8>> {
    let k = side as f32;
    let (left, top, wide) = match within {
        Within::Hoop(x, y, r) => (((x - r) * k).round(), ((y - r) * k).round(), (2.0 * r * k).round() as usize),
        _ => (0.0, 0.0, side),
    };
    let [all, out] = LIKENESS.get()?(name, wide)?;
    // Its shadow on what is behind it, down and to the right
    let shadow = blurred(&all, wide, 2.0 / 64.0);
    let drop = (2.5 / 64.0 * wide as f32) as usize;
    let behind: Vec<u8> = picture.chunks_exact(4).map(|p| p[3]).collect();
    let first = |line: &dyn Fn(usize, usize) -> usize| (0..side).find(|a| (0..side).any(|b| behind[line(*a, b)] > 127)).unwrap_or(0);
    let corner = (first(&|x, y| y * side + x), first(&|y, x| y * side + x));
    for (i, (all, out)) in all.chunks_exact(4).zip(out.chunks_exact(4)).enumerate() {
        let (px, py) = (i % wide, i / wide);
        let (x, y) = (left as usize + px, top as usize + py);
        let at = y * side + x;
        let Some(under) = picture.get_mut(at * 4..at * 4 + 4) else { continue };
        let much = match within {
            Within::Hoop(cx, cy, r) => (r * k - (x as f32 + 0.5 - cx * k).hypot(y as f32 + 0.5 - cy * k) + 0.5).clamp(0.0, 1.0),
            Within::Nothing(_) => 1.0,
            // The outline needs room at the picture's edge
            Within::Frame(open) => {
                let edge = (4.5 / 64.0 * k) as usize;
                let from = if open { (edge, edge) } else { corner };
                (x >= from.0 && y >= from.1 && x.max(y) < side - edge) as u8 as f32
            }
        };
        if px >= drop && py >= drop && under[3] > 0 {
            let dark = 1.0 - 0.6 * much * shadow[(py - drop) * wide + px - drop] / 255.0;
            under[..3].iter_mut().for_each(|c| *c = (*c as f32 * dark) as u8);
        }
        let inside = if let Within::Hoop(..) = within { 1.0 } else { behind[at] as f32 / 255.0 };
        over(under, std::array::from_fn(|c| out[c] as f32 + (all[c] as f32 - out[c] as f32) * inside), much);
    }
    let finished = match within {
        Within::Hoop(..) => return Some(picture),
        Within::Frame(_) => edged(&edged(&edged(&picture, side, 0.7 / 64.0, [0.0; 3]), side, 1.3 / 64.0, [255.0; 3]), side, 1.0 / 64.0, [0.0; 3]),
        Within::Nothing(color) => edged(&picture, side, 1.6 / 64.0, color),
    };
    // And a soft shadow round it all
    let mut whole = Vec::with_capacity(finished.len());
    for (p, dark) in finished.chunks_exact(4).zip(blurred(&finished, side, 2.0 / 64.0)) {
        let mut to = [0, 0, 0, (dark * 0.85) as u8];
        over(&mut to, std::array::from_fn(|c| p[c] as f32), 1.0);
        whole.extend(to);
    }
    Some(whole)
}

/// A picture's alpha, blurred this wide.
fn blurred(picture: &[u8], side: usize, wide: f32) -> Vec<f32> {
    let r = (wide * side as f32) as usize;
    let mut a: Vec<f32> = picture.chunks_exact(4).map(|p| p[3] as f32).collect();
    // Along the rows and turned over, twice each way
    for _ in 0..4 {
        a = (0..side * side)
            .map(|i| {
                let (x, y) = (i / side, i % side);
                (x.saturating_sub(r)..(x + r + 1).min(side)).map(|x| a[y * side + x]).sum::<f32>() / (2 * r + 1) as f32
            })
            .collect();
    }
    a
}

/// The picture on its own shape made this much wider, in a colour.
fn edged(picture: &[u8], side: usize, width: f32, color: [f32; 3]) -> Vec<u8> {
    let r = width * side as f32;
    let n = r.ceil() as isize;
    let near: Vec<_> = (-n..=n).flat_map(|y| (-n..=n).map(move |x| (x, y, (r + 0.5 - (x as f32).hypot(y as f32)).min(1.0)))).filter(|p| p.2 > 0.0).collect();
    let mut wider = vec![0; picture.len()];
    for (i, to) in wider.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % side) as isize, (i / side) as isize);
        let inside = |v: isize| (0..side as isize).contains(&v);
        let shape = near.iter().filter(|(dx, dy, _)| inside(x + dx) && inside(y + dy));
        let alpha = shape.map(|(dx, dy, k)| picture[((y + dy) as usize * side + (x + dx) as usize) * 4 + 3] as f32 * k).fold(0.0, f32::max);
        let [r, g, b] = color.map(|c| c * alpha / 255.0);
        over(to, [r, g, b, alpha], 1.0);
        over(to, std::array::from_fn(|c| picture[i * 4 + c] as f32), 1.0);
    }
    wider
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
        // A grey square for each of the game's people
        _ = LIKENESS.set(Box::new(|_, side| Some([vec![128; side * side * 4], vec![128; side * side * 4]])));
        assert!(LIVING.iter().all(|l| ART.iter().any(|a| a.0 == l.0)));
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

    /// Writes to `HP2_LIVING` the pictures with someone in them, `hash.rgba`.
    #[test]
    #[ignore = "needs the game's files"]
    fn draw_the_living() {
        let Ok(dir) = std::env::var("HP2_LIVING") else { return };
        let game = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game");
        _ = LIKENESS.set(Box::new(move |name, side| hp2_gpu::figure::draw(&game, name, side)));
        std::thread::scope(|s| {
            for (hash, name, _) in LIVING {
                let dir = &dir;
                s.spawn(move || {
                    let (_, _, levels) = redraw(*hash).unwrap_or_else(|| panic!("no {name}"));
                    std::fs::write(format!("{dir}/{hash:016x}.rgba"), &levels[0]).unwrap();
                });
            }
        });
    }
}
