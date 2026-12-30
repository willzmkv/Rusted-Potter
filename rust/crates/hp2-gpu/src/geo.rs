//! The game's `.geo` files: models, their textures, and where a level puts them.
//!
//! Every pointer is relative to the field that holds it. The parts read here:
//!
//! | At | What |
//! |---|---|
//! | 0x0C, 0x10 | models: count, table of 0xD8-byte records |
//! | 0x14, 0x18 | textures: count, table of 0x80-byte records |
//! | 0x2C, 0x30 | levels only: 1, the level block; its +0x64, +0x68 are the placements' count and table (0xA0 bytes each) |
//!
//! A model is one vertex list and one list of 16-bit indices, cut into triangle strips that each name a texture.
//! Colours are for the console's "modulate 2x": 0x7F leaves the texture as it is.

pub struct Texture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// RGBA, top row first.
    pub pixels: Vec<u8>,
    pub has_alpha: bool,
}

#[derive(Clone, Copy)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// RGBA, 127 for "as it is".
    pub color: [u8; 4],
    /// A skinned model's: bones of the skeleton and their weights.
    pub bones: [(u8, f32); 2],
}

pub struct Strip {
    /// None: plain colour, as the car's glass.
    pub texture: Option<usize>,
    pub flags: u32,
    /// Triangle list into the model's vertices.
    pub triangles: Vec<[u32; 3]>,
}

pub struct Model {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub strips: Vec<Strip>,
}

pub struct Placement {
    pub model: usize,
    pub pos: [f32; 3],
    /// Quaternion, x y z w.
    pub turn: [f32; 4],
    pub scale: [f32; 3],
}

pub struct Geo {
    pub textures: Vec<Texture>,
    pub models: Vec<Model>,
    pub placements: Vec<Placement>,
}

/// More of anything than this in one file means it was read wrong.
const MANY: usize = 1 << 16;

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl Reader<'_> {
    pub(crate) fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.0.get(at..at.checked_add(N)?)?.try_into().ok()
    }
    fn u32(&self, at: usize) -> Option<u32> {
        self.bytes(at).map(u32::from_le_bytes)
    }
    pub(crate) fn count(&self, at: usize) -> Option<usize> {
        self.u32(at).map(|n| n as usize).filter(|n| *n < MANY)
    }
    pub(crate) fn f32s<const N: usize>(&self, at: usize) -> Option<[f32; N]> {
        let mut out = [0.0; N];
        for (i, v) in out.iter_mut().enumerate() {
            *v = f32::from_le_bytes(self.bytes(at + 4 * i)?);
        }
        Some(out)
    }
    pub(crate) fn pointer(&self, at: usize) -> Option<usize> {
        at.checked_add(self.u32(at).filter(|v| *v != 0)? as usize).filter(|p| *p < self.0.len())
    }
    pub(crate) fn name(&self, at: usize) -> String {
        let text = self.pointer(at).map_or(&[][..], |p| &self.0[p..(p + 48).min(self.0.len())]);
        text.iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
    }
}

pub fn parse(data: &[u8]) -> Option<Geo> {
    let r = Reader(data);
    let list = |count: usize, table: usize, size: usize| {
        let n = r.count(count).unwrap_or(0);
        r.pointer(table).filter(|_| n > 0).map_or(vec![], |at| (0..n).map(|i| at + i * size).collect::<Vec<_>>())
    };
    let textures = list(0x14, 0x18, 0x80).into_iter().map(|at| texture(&r, at)).collect::<Option<Vec<_>>>()?;
    let models = list(0x0C, 0x10, 0xD8).into_iter().map(|at| model(&r, at)).collect::<Option<Vec<_>>>()?;
    let level = r.u32(0x2C).filter(|n| *n > 0).and_then(|_| r.pointer(0x30));
    let placements = level.map_or(vec![], |at| list(at + 0x64, at + 0x68, 0xA0));
    let placements = placements.into_iter().filter_map(|at| placement(&r, at, models.len())).collect();
    Some(Geo { textures, models, placements })
}

fn placement(r: &Reader, at: usize, models: usize) -> Option<Placement> {
    Some(Placement {
        model: r.count(at + 0x48).filter(|m| *m < models)?,
        pos: r.f32s(at + 4)?,
        turn: r.f32s(at + 0x1C)?,
        scale: r.f32s(at + 0x30)?,
    })
}

fn model(r: &Reader, at: usize) -> Option<Model> {
    const SKINNED: u32 = 0x10000;
    let flags = r.u32(at + 8)?;
    let (nv, ni, ns) = (r.count(at + 0xC)?, r.count(at + 0x18)?, r.count(at + 0x20)?);
    let name = r.name(at + 4);
    let empty = Model { name: name.clone(), vertices: vec![], strips: vec![] };
    let (Some(verts), Some(indices), Some(strips)) =
        (r.pointer(at + 0x10), r.pointer(at + 0x1C), r.pointer(at + 0x24))
    else {
        return Some(empty);
    };
    let skinned = flags & SKINNED != 0;
    // The colours painted on a level's models: a palette, and each vertex's entry in it.
    let shades = r.count(at + 0xD0).unwrap_or(0);
    let palette = r.pointer(at + 0xC4).filter(|p| *p > verts && p + 4 * shades <= indices);
    let entries = r.pointer(at + 0xCC).filter(|p| *p > verts && p + 4 * nv <= indices);
    let painted = |i: usize| Some(palette? + 4 * r.count(entries? + 4 * i).filter(|e| *e < shades)?);
    let bones = r.pointer(at + 0xC0).filter(|_| skinned);
    let bone = |v: usize, i: usize| Some((r.bytes::<1>(bones? + slot(r.bytes::<1>(v + 20 + i)?[0]))?[0], r.f32s::<1>(v + 12 + 4 * i)?[0]));
    let mut vertices = Vec::with_capacity(nv);
    for i in 0..nv {
        let v = verts + i * if skinned { 40 } else { 24 };
        // position; two weights and bones; normal; colour; texture
        let (normal, uv) = if skinned { (v + 24, v + 32) } else { (v + 12, v + 16) };
        let color = if skinned { Some(v + 28) } else { painted(i) };
        let [b, g, red, a] = color.map_or(Some([127, 127, 127, 255]), |c| r.bytes(c))?;
        vertices.push(Vertex {
            pos: r.f32s(v)?,
            normal: unpack_normal(r.u32(normal)?),
            uv: r.f32s(uv)?,
            color: [red, g, b, a],
            bones: [0, 1].map(|i| bone(v, i).filter(|b| b.1 > 0.0).unwrap_or_default()),
        });
    }
    let index = |i: usize| r.bytes(indices + 2 * i).map(|b| u16::from_le_bytes(b) as u32).filter(|v| (*v as usize) < nv);
    let mut out = Vec::with_capacity(ns);
    let mut first = 0;
    for s in 0..ns {
        let s = strips + 16 * s;
        let count = r.count(s)?;
        if first + count + 2 > ni {
            return Some(empty);
        }
        let triangles = (first..first + count)
            .filter_map(|i| {
                let [a, b, c] = [index(i)?, index(i + 1)?, index(i + 2)?];
                (a != b && b != c && a != c).then_some(if (i - first) % 2 == 0 { [a, b, c] } else { [b, a, c] })
            })
            .collect();
        out.push(Strip { texture: r.count(s + 4), flags: r.u32(s + 12)?, triangles });
        first += count + 2;
    }
    Some(Model { name, vertices, strips: out })
}

/// A vertex names a bone by its place in the shader's constants: three to a bone, with a gap after the 31st.
pub(crate) fn slot(b: u8) -> usize {
    let n = b as usize / 3;
    if n >= 32 { n - 14 } else { n }
}

/// 11, 11 and 10 signed bits.
fn unpack_normal(n: u32) -> [f32; 3] {
    let n = n as i32;
    [((n << 21) >> 21) as f32 / 1023.0, ((n << 10) >> 21) as f32 / 1023.0, (n >> 22) as f32 / 511.0]
}

pub(crate) fn texture(r: &Reader, at: usize) -> Option<Texture> {
    const DXT1: u32 = 2;
    const DXT3: u32 = 4;
    const ARGB_SWIZZLED: u32 = 6;
    let (width, height) = (r.u32(at + 0x30)?, r.u32(at + 0x34)?);
    let mut t = Texture { name: r.name(at + 0x40), width: 1, height: 1, pixels: vec![255; 4], has_alpha: false };
    let Some(data) = r.pointer(at + 0x64).and_then(|p| r.0.get(p..)) else { return Some(t) };
    if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
        return Some(t);
    }
    let (w, h) = (width as usize, height as usize);
    let pixels = match r.u32(at + 0x38)? {
        DXT1 => blocks(data, w, h, false),
        DXT3 => blocks(data, w, h, true),
        ARGB_SWIZZLED => swizzled(data, w, h),
        _ => None,
    };
    if let Some(pixels) = pixels {
        t.has_alpha = pixels.iter().skip(3).step_by(4).any(|&a| a < 250);
        (t.width, t.height, t.pixels) = (width, height, pixels);
    }
    Some(t)
}

fn blocks(data: &[u8], w: usize, h: usize, explicit_alpha: bool) -> Option<Vec<u8>> {
    let size = if explicit_alpha { 16 } else { 8 };
    let mut out = vec![0; w * h * 4];
    for (n, block) in data.get(..w.div_ceil(4) * h.div_ceil(4) * size)?.chunks_exact(size).enumerate() {
        let (alpha, color) = block.split_at(size - 8);
        let ends = [u16::from_le_bytes([color[0], color[1]]), u16::from_le_bytes([color[2], color[3]])];
        let rgb = ends.map(|c| {
            let (r, g, b) = ((c >> 11) as u32, (c >> 5 & 63) as u32, (c & 31) as u32);
            [r * 255 / 31, g * 255 / 63, b * 255 / 31]
        });
        let mix = |a: u32, b: u32, d: u32| {
            let [x, y] = rgb;
            [0, 1, 2].map(|i| (x[i] * a + y[i] * b) / d)
        };
        let four = explicit_alpha || ends[0] > ends[1];
        let palette = if four { [rgb[0], rgb[1], mix(2, 1, 3), mix(1, 2, 3)] } else { [rgb[0], rgb[1], mix(1, 1, 2), [0; 3]] };
        let picks = u32::from_le_bytes([color[4], color[5], color[6], color[7]]);
        let (bx, by) = (n % w.div_ceil(4) * 4, n / w.div_ceil(4) * 4);
        for i in 0..16 {
            let (x, y) = (bx + i % 4, by + i / 4);
            if x >= w || y >= h {
                continue;
            }
            let pick = (picks >> (2 * i) & 3) as usize;
            let a = match alpha.get(i / 2) {
                Some(pair) => (pair >> (4 * (i % 2)) & 15) * 17,
                None => if four || pick != 3 { 255 } else { 0 },
            };
            let [r, g, b] = palette[pick].map(|c| c as u8);
            out[(y * w + x) * 4..][..4].copy_from_slice(&[r, g, b, a]);
        }
    }
    Some(out)
}

fn swizzled(data: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    if !w.is_power_of_two() || !h.is_power_of_two() {
        return None;
    }
    let data = data.get(..w * h * 4)?;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            // The bits of x and y take turns until the shorter side runs out.
            let (mut at, mut bit, mut mask) = (0, 0, 1);
            while mask < w || mask < h {
                for (v, side) in [(x, w), (y, h)] {
                    if mask < side {
                        at |= usize::from(v & mask != 0) << bit;
                        bit += 1;
                    }
                }
                mask <<= 1;
            }
            let p = &data[at * 4..][..4];
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_is_not_a_model() {
        assert!(parse(&[]).is_none_or(|g| g.models.is_empty()));
        assert!(parse(&[0xFF; 4096]).is_none_or(|g| g.models.is_empty()));
    }

    #[test]
    fn dxt1_block() {
        // Red and blue ends, the first row all red, the rest blue.
        let block = [0x00, 0xF8, 0x1F, 0x00, 0x00, 0x55, 0x55, 0x55];
        let px = blocks(&block, 4, 4, false).unwrap();
        assert_eq!(px[..4], [255, 0, 0, 255]);
        assert_eq!(px[16..20], [0, 0, 255, 255]);
    }

    #[test]
    fn normals_have_length_one() {
        let n = unpack_normal(0x3FF);
        assert!((n[0] - 1.0).abs() < 1e-3 && n[1] == 0.0 && n[2] == 0.0);
        assert!((unpack_normal(0x8000_0000)[2] + 1.0).abs() < 0.01);
    }

    /// The real files, where the game is there to read.
    #[test]
    fn the_games_own_files() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game");
        let Ok(car) = std::fs::read(dir.join("FordAng.geo")) else { return };
        let car = parse(&car).unwrap();
        assert_eq!((car.models.len(), car.textures.len()), (13, 30));
        assert!(car.models.iter().all(|m| !m.strips.is_empty()));
        let night = parse(&std::fs::read(dir.join("Hogwarts_Night.geo")).unwrap()).unwrap();
        assert!(night.placements.len() > 290, "{}", night.placements.len());
        assert!(night.models.iter().any(|m| m.name.starts_with("EFX_LITWINDOWSLARGE") && m.vertices.len() == 4));
    }
}
