//! Harry at the Burrow. He wears his jumper there, as the Weasleys wear theirs, not the school's robes. The game has no
//! such Harry: under the robes his jumper has neither sleeves nor shoulders. It does have such a Ron, so Harry's robes
//! are made over into sleeves of the shape of Ron's, in the knitting of Harry's own jumper, and what is still open
//! between them and it is sewn up from edge to edge. The rest of him stays as it is. All of it comes from the player's
//! copy, in memory.

use crate::geo::Reader;
use std::collections::HashSet;
use std::ops::Range;

/// A stretch of Harry's file and what it is to be instead.
#[derive(Debug)]
pub struct Patch {
    pub at: usize,
    pub was: Vec<u8>,
    pub new: Vec<u8>,
}

/// A skinned vertex: position, two weights, two bones and the weights again as bytes, normal, colour, place in the texture.
const VERTEX: usize = 40;
const SIDE: usize = 256;

struct Mesh {
    vertices: usize,
    count: usize,
    indices: usize,
    /// Of each strip, how many triangles.
    strips: Vec<usize>,
    /// The bone of the skeleton that each of the mesh's own bones is.
    bones: usize,
}

fn mesh(r: &Reader, name: &str) -> Option<Mesh> {
    let at = (0..r.count(0x0C)?).map(|i| r.pointer(0x10).map(|p| p + i * 0xD8)).find(|at| at.is_some_and(|at| r.name(at + 4) == name))??;
    let strips = r.pointer(at + 0x24)?;
    Some(Mesh {
        vertices: r.pointer(at + 0x10)?,
        count: r.count(at + 0xC)?,
        indices: r.pointer(at + 0x1C)?,
        strips: (0..r.count(at + 0x20)?).map(|s| r.count(strips + 16 * s)).collect::<Option<_>>()?,
        bones: r.pointer(at + 0xC0)?,
    })
}

#[derive(Debug)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    /// Bone of the skeleton and its weight.
    bones: [(u8, f32); 2],
}

fn vertex(r: &Reader, m: &Mesh, i: usize) -> Option<Vertex> {
    let at = m.vertices + i * VERTEX;
    let weights: [f32; 2] = r.f32s(at + 12)?;
    let [a, b, ..]: [u8; 4] = r.bytes(at + 20)?;
    let bone = |b: u8| r.bytes::<1>(m.bones + slot(b)).map(|b| b[0]);
    let second = if weights[1] > 0.0 { (bone(b)?, weights[1]) } else { (0, 0.0) };
    Some(Vertex { pos: r.f32s(at)?, uv: r.f32s(at + 32)?, bones: [(bone(a)?, weights[0]), second] })
}

/// A vertex names a bone by its place in the shader's constants: three to a bone, with a gap after the 31st.
fn slot(b: u8) -> usize {
    let n = b as usize / 3;
    if n >= 32 { n - 14 } else { n }
}

/// The triangles of a mesh's strips, each strip as the runs of its indices whose triangles are all wanted.
fn runs(r: &Reader, m: &Mesh, wanted: impl Fn([usize; 3]) -> bool) -> Option<Vec<(bool, Vec<u16>)>> {
    let (mut out, mut first) = (vec![], 0);
    for &n in &m.strips {
        let index = (0..n + 2).map(|i| r.bytes(m.indices + 2 * (first + i)).map(u16::from_le_bytes)).collect::<Option<Vec<_>>>()?;
        let mut run: Option<usize> = None;
        for i in 0..=n {
            let good = i < n && {
                let t = [index[i], index[i + 1], index[i + 2]].map(usize::from);
                t[0] != t[1] && t[1] != t[2] && t[0] != t[2] && wanted(t)
            };
            match (run, good) {
                (None, true) => run = Some(i),
                (Some(from), false) => {
                    out.push((from % 2 == 1, index[from..i + 2].to_vec()));
                    run = None;
                }
                _ => {}
            }
        }
        first += n + 2;
    }
    Some(out)
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A sleeve in Ron's texture, in pixels, and before its beginning what goes up from it to the collar.
const SLEEVE: (Range<f32>, Range<f32>) = (-28.0..126.0, 160.5..256.0);
/// Where Harry's texture has room for it, once his robes are gone.
const SLEEVE_AT: (Range<f32>, Range<f32>) = (135.0..254.0, 1.0..76.0);
/// Rows of his knitting that hold four plaits: they come round again every 6.56 rows and 9.26 columns.
const ROUND: f32 = 4.0 * 6.56;

fn fit(x: f32, from: &Range<f32>, to: &Range<f32>) -> f32 {
    to.start + (x - from.start) / (from.end - from.start) * (to.end - to.start)
}

type Triangle = [usize; 3];

/// The triangles of runs, all the same way round.
fn triangles(runs: &[(bool, Vec<u16>)]) -> Vec<Triangle> {
    let turned = |odd: bool, t: &[u16]| {
        let [a, b, c] = [t[0], t[1], t[2]].map(usize::from);
        if odd { [b, a, c] } else { [a, b, c] }
    };
    runs.iter().flat_map(|(odd, run)| run.windows(3).enumerate().map(move |(i, t)| turned(odd ^ (i % 2 == 1), t))).collect()
}

/// The edges a surface ends at, as rings: each edge begins where the one before it ends. The same place can be more
/// than one vertex, where the texture has a seam.
fn rings(all: &[Vertex], surface: &[Triangle]) -> Vec<Vec<[usize; 2]>> {
    let place = |i: usize| all[i].pos.map(|x| (x * 1e4).round() as i32);
    let edges = || surface.iter().flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]]).filter(|e| place(e[0]) != place(e[1]));
    let there: HashSet<_> = edges().map(|e| e.map(place)).collect();
    let mut open: Vec<[usize; 2]> = edges().filter(|&[a, b]| !there.contains(&[place(b), place(a)])).collect();
    let mut out = vec![];
    while let Some(first) = open.pop() {
        let mut ring = vec![first];
        while let Some(next) = open.iter().position(|e| place(e[0]) == place(ring[ring.len() - 1][1])) {
            ring.push(open.swap_remove(next));
        }
        out.push(ring);
    }
    out
}

/// The new mesh as it grows: vertices as the game keeps them, and runs of triangles.
struct Cloth {
    vertices: Vec<u8>,
    runs: Vec<(bool, Vec<u16>)>,
    /// The bones of the skeleton its vertices hang on; there are places for 36 in the robes.
    bones: Vec<u8>,
}

impl Cloth {
    /// Puts a vertex in with another's normal and colour, and gives its number.
    fn add(&mut self, like: [u8; VERTEX], pos: [f32; 3], bones: [(u8, f32); 2], uv: [f32; 2]) -> Option<u16> {
        let n = u16::try_from(self.vertices.len() / VERTEX).ok()?;
        let mut raw = like;
        let mut floats = |at: usize, all: &[f32]| {
            all.iter().enumerate().for_each(|(i, x)| raw[at + 4 * i..at + 4 * i + 4].copy_from_slice(&x.to_le_bytes()));
        };
        floats(0, &pos);
        floats(12, &[bones[0].1, bones[1].1]);
        floats(32, &uv);
        let mut own = |bone: u8| {
            let n = self.bones.iter().position(|b| *b == bone).unwrap_or_else(|| {
                self.bones.push(bone);
                self.bones.len() - 1
            });
            // As `slot`, the other way
            (n < 36).then_some(3 * if n >= 31 { n + 14 } else { n } as u8)
        };
        raw[20] = own(bones[0].0)?;
        raw[21] = if bones[1].1 > 0.0 { own(bones[1].0)? } else { 0 };
        raw[22] = (bones[0].1 * 255.0).round() as u8;
        raw[23] = 255 - raw[22];
        self.vertices.extend(raw);
        Some(n)
    }
}

/// What to change in Harry's file (`harry.geo`), given that of the Weasleys at home (`BurChars.geo`).
pub fn dress(harry: &[u8], weasleys: &[u8]) -> Option<Vec<Patch>> {
    let (h, w) = (Reader(harry), Reader(weasleys));
    let (robes, body, ron) = (mesh(&h, "CLOAK_6")?, mesh(&h, "BODY_3")?, mesh(&w, "RON_BODY_13")?);
    let of = |r: &Reader, m: &Mesh| (0..m.count).map(|i| vertex(r, m, i)).collect::<Option<Vec<_>>>();
    let (his, mut rons) = (of(&h, &body)?, of(&w, &ron)?);
    let size = SIDE as f32;
    for v in &mut rons {
        // His pieces lie in different rounds of the same picture. The trousers end just where a round does
        v.uv = v.uv.map(|x| ((x - 0.001).rem_euclid(1.0) + 0.001) * size);
        (v.pos, v.bones) = fitted(v);
    }
    let like = |r: &Reader, m: &Mesh, i: usize| r.bytes::<VERTEX>(m.vertices + i * VERTEX);
    let sleeve_uv = |uv: [f32; 2]| [fit(uv[0], &SLEEVE.0, &SLEEVE_AT.0) / size, fit(uv[1], &SLEEVE.1, &SLEEVE_AT.1) / size];

    let mut cloth = Cloth { vertices: vec![], runs: vec![], bones: vec![] };
    let is_sleeve = |v: &Vertex| v.pos[1] > 0.5 && v.uv[0] < SLEEVE.0.end + 1.0 && v.uv[1] > SLEEVE.1.start - 1.0;
    let sleeves = runs(&w, &ron, |t| t.iter().all(|&i| is_sleeve(&rons[i])))?;
    let mut place = vec![None; rons.len()];
    for (odd, run) in &sleeves {
        let mut new = vec![];
        for i in run.iter().map(|&i| i as usize) {
            if place[i].is_none() {
                place[i] = Some(cloth.add(like(&w, &ron, i)?, rons[i].pos, rons[i].bones, sleeve_uv(rons[i].uv))?);
            }
            new.push(place[i]?);
        }
        cloth.runs.push((*odd, new));
    }

    // The one large opening in his own jumper: down round one arm, up its back, across, round the other, and along the
    // collar behind
    let knit = |i: usize| his[i].uv[0] < 0.53 && his[i].uv[1] < 0.31;
    let surface = triangles(&runs(&h, &body, |t| t.into_iter().all(knit))?);
    let opening = rings(&his, &surface).into_iter().max_by_key(Vec::len)?;
    let n = opening.len();
    let at = |i: usize| his[opening[i % n][0]].pos;
    let far = |side: f32, there: &dyn Fn([f32; 3]) -> bool| {
        (0..n).filter(|&i| there(at(i))).max_by(|&a, &b| (at(a)[0] * side).total_cmp(&(at(b)[0] * side)))
    };
    let corners = |side: f32| Some((far(side, &|p| p[1] > 1.11)?, far(side, &|p| p[1] > 1.04 && p[2] > 0.07)?));
    let ((collar_l, back_l), (collar_r, back_r)) = (corners(1.0)?, corners(-1.0)?);
    // From one corner on to another, the way the edges go
    let path = |from: usize, to: usize| (from..from + (to + n - from) % n).map(|i| opening[i % n]).collect::<Vec<_>>();

    // Behind, between the back and the collar: his own knitting goes on, four plaits further down in the picture
    let (mut back, mut collar) = (path(back_l, back_r), path(collar_r, collar_l));
    if back.iter().any(|e| his[e[0]].pos[1] < 1.0) {
        (back, collar) = (path(back_r, back_l), path(collar_l, collar_r));
    }
    if back.len() != collar.len() {
        return None;
    }
    collar.reverse();
    for (low, high) in back.iter().zip(&collar) {
        let high = [high[1], high[0]];
        let mut quad = vec![];
        for k in 0..2 {
            let (a, b) = (&his[low[k]], &his[high[k]]);
            let row = a.uv[1] + ROUND / size;
            quad.push(cloth.add(like(&h, &body, low[k])?, a.pos, a.bones, [a.uv[0], row])?);
            // His knitting has 184 rows to the metre
            let above = [a.uv[0], row - distance(a.pos, b.pos) * 184.0 / size];
            quad.push(cloth.add(like(&h, &body, high[k])?, b.pos, b.bones, above)?);
        }
        // Seen from outside the edge of the back goes the other way in this piece
        cloth.runs.push((true, quad));
    }

    // The shoulders: from each armhole to the ring its sleeve begins with
    let sewn = triangles(&sleeves);
    for ring in rings(&rons, &sewn) {
        let height = ring.iter().map(|e| rons[e[0]].pos[1]).sum::<f32>() / ring.len() as f32;
        if height < 0.9 {
            continue;
        }
        let side = rons[ring[0][0]].pos[0].signum();
        let (c, b) = if side > 0.0 { (collar_l, back_l) } else { (collar_r, back_r) };
        let mut hole: Vec<usize> = path(b, c).iter().map(|e| e[0]).chain([opening[c][0]]).collect();
        if hole.iter().any(|&i| his[i].pos[0] * side < 0.0) {
            hole = path(c, b).iter().map(|e| e[0]).chain([opening[b][0]]).collect();
        }
        // The sleeve's ring against the way of its edges, from the seam of its texture on
        let mut ring: Vec<[usize; 2]> = ring.iter().rev().map(|e| [e[1], e[0]]).collect();
        let seam = (0..ring.len()).find(|&i| ring[i][0] != ring[(i + ring.len() - 1) % ring.len()][1])?;
        ring.rotate_left(seam);
        let ends: Vec<usize> = ring.iter().map(|e| e[0]).chain([ring[ring.len() - 1][1]]).collect();
        let near = |&a: &usize, &b: &usize| {
            let to = |i: usize| distance(his[i].pos, rons[ends[0]].pos);
            to(a).total_cmp(&to(b))
        };
        let start = hole.iter().copied().min_by(near)?;
        let start = hole.iter().position(|i| *i == start)?;
        hole.rotate_left(start);
        hole.push(hole[0]);
        sew(&mut cloth, &hole, &ends, |i| like(&h, &body, i).map(|l| (l, &his[i])), |i| like(&w, &ron, i).map(|l| (l, &rons[i])), sleeve_uv)?;
    }
    if cloth.vertices.len() > robes.count * VERTEX {
        return None;
    }

    let mut patches = vec![];
    let mut change = |at: usize, new: Vec<u8>| -> Option<()> {
        patches.push(Patch { at, was: harry.get(at..at + new.len())?.to_vec(), new });
        Some(())
    };
    change(robes.vertices, cloth.vertices)?;
    change(robes.bones, cloth.bones)?;
    change(robes.indices, strips(&cloth.runs, &robes.strips)?)?;

    // The ends of his sleeves would show through: they are drawn in to a point inside him
    let mut hide = |m: &Mesh, gone: &dyn Fn(&Vertex) -> bool| -> Option<()> {
        let all = of(&h, m)?;
        let mut raw = harry.get(m.vertices..m.vertices + m.count * VERTEX)?.to_vec();
        let mut hidden: Option<[u8; 24]> = None;
        for v in raw.chunks_exact_mut(VERTEX).zip(&all).filter(|(_, v)| gone(v)).map(|(raw, _)| raw) {
            let to = hidden.get_or_insert_with(|| {
                let [x, y, z] = [0.0f32, 0.8, 0.0].map(f32::to_le_bytes);
                let mut to = [0; 24];
                to.copy_from_slice(&v[..24]);
                to[..12].copy_from_slice(&[x, y, z].concat());
                to
            });
            v[..24].copy_from_slice(to);
        }
        change(m.vertices, raw)
    };
    hide(&mesh(&h, "SLEEVE_L_4")?, &|_| true)?;
    hide(&mesh(&h, "SLEEVE_R_5")?, &|_| true)?;
    // And his shadow has no skirts
    hide(&mesh(&h, "SHADOW_CLOAK_16")?, &|v| v.pos[1] < 0.6)?;

    let at = |r: &Reader, name: &str| {
        let list = r.pointer(0x18)?;
        (0..r.count(0x14)?).map(|i| list + i * 0x80).find(|at| r.name(at + 0x40) == name)
    };
    let own = at(&h, "HRY_Body_PP")?;
    let cloth = crate::geo::texture(&h, own).filter(|t| (t.width, t.height) == (256, 256))?.pixels;
    let data = h.pointer(own + 0x64)?;
    let mut levels = h.count(own + 0x4C)?;
    let mut picture = paint(cloth);
    let mut side = SIDE;
    let mut raw = vec![];
    while levels > 0 && side > 0 {
        raw.extend(swizzled(&picture, side));
        picture = halved(&picture, side);
        (side, levels) = (side / 2, levels - 1);
    }
    change(data, raw)?;
    Some(patches)
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// Sews two edges together, that of his jumper and that of a sleeve, always by the shorter stitch. The knitting is that
/// of the sleeve gone on.
fn sew<'a>(
    cloth: &mut Cloth,
    hole: &[usize],
    ring: &[usize],
    his: impl Fn(usize) -> Option<([u8; VERTEX], &'a Vertex)>,
    rons: impl Fn(usize) -> Option<([u8; VERTEX], &'a Vertex)>,
    uv: impl Fn([f32; 2]) -> [f32; 2],
) -> Option<()> {
    let sleeve = ring.iter().map(|&i| rons(i)).collect::<Option<Vec<_>>>()?;
    let edge = hole.iter().map(|&i| his(i)).collect::<Option<Vec<_>>>()?;
    let (mut i, mut j) = (0, 0);
    let mut stitches = vec![];
    while i + 1 < edge.len() || j + 1 < sleeve.len() {
        let along = (i + 1 < edge.len()).then(|| distance(edge[i + 1].1.pos, sleeve[j].1.pos));
        let across = (j + 1 < sleeve.len()).then(|| distance(edge[i].1.pos, sleeve[j + 1].1.pos));
        if across.is_none_or(|d| along.is_some_and(|a| a <= d)) {
            stitches.push([(true, i + 1), (true, i), (false, j)]);
            i += 1;
        } else {
            stitches.push([(true, i), (false, j), (false, j + 1)]);
            j += 1;
        }
    }
    let mut new = [vec![], vec![]];
    for (k, (like, v)) in edge.iter().enumerate() {
        // The place of the ring nearest to it; the seam is nearest to both its ends
        let nearest = |j: usize| {
            let (a, b) = (sleeve[j].1, sleeve[j + 1].1);
            let dot = |u: [f32; 3]| (0..3).map(|i| u[i] * (b.pos[i] - a.pos[i])).sum::<f32>();
            let t = (dot([0, 1, 2].map(|i| v.pos[i] - a.pos[i])) / distance(a.pos, b.pos).powi(2)).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            (distance(v.pos, [0, 1, 2].map(|i| mix(a.pos[i], b.pos[i]))), [mix(a.uv[0], b.uv[0]), mix(a.uv[1], b.uv[1])])
        };
        let (far, at) = match k {
            0 => nearest(0),
            k if k + 1 == edge.len() => nearest(sleeve.len() - 2),
            _ => (0..sleeve.len() - 1).map(nearest).min_by(|a, b| a.0.total_cmp(&b.0))?,
        };
        // A sleeve has 307 pixels of the picture to the metre
        new[1].push(cloth.add(*like, v.pos, v.bones, uv([(at[0] - far * 307.0).max(SLEEVE.0.start), at[1]]))?);
    }
    for (like, v) in &sleeve {
        new[0].push(cloth.add(*like, v.pos, v.bones, uv(v.uv))?);
    }
    cloth.runs.extend(stitches.iter().map(|t| (false, t.iter().map(|&(his, i)| new[his as usize][i]).collect())));
    Some(())
}

/// A vertex of Ron's sleeves on Harry: his hands are a little higher and his arms longer.
fn fitted(v: &Vertex) -> ([f32; 3], [(u8, f32); 2]) {
    const CHEST: u8 = 14;
    let [x, y, z] = v.pos;
    let out = smooth(0.13, 0.30, x.abs());
    let pos = [x * (1.04 - 0.01 * out), y + 0.018 * smooth(0.7, 1.05, y) * (1.0 - out) - 0.008 * out, z * 1.03];
    // Shoulder, upper arm, elbow and forearm, which turns with the hand
    let arm = if x > 0.0 { [55, 56, 57, 58] } else { [30, 70, 71, 72] };
    let bone = |b: u8| match b {
        47 | 61 => arm[0],
        48 | 62 => arm[1],
        49 | 63 => arm[2],
        52 | 66 => arm[3],
        _ => CHEST,
    };
    let [(a, p), (b, q)] = v.bones.map(|(b, w)| (bone(b), w));
    let below = |b: u8| b == arm[2] || b == arm[3];
    if below(a) && (q <= 0.0 || below(b)) {
        // Ron's forearm is one bone. Harry's robes go over from the one to the other along it, by as much as this
        let turned = ((0.52 * pos[0].abs() - 0.85 * pos[1] + 0.505) / 0.11).clamp(0.0, 1.0);
        return (pos, [(arm[2], 1.0 - turned), (arm[3], turned)]);
    }
    (pos, if a == b || q <= 0.0 { [(a, 1.0), (a, 0.0)] } else { [(a, p), (b, q)] })
}

/// Runs of triangles as strips of the lengths given; what is left over of them draws nothing.
fn strips(runs: &[(bool, Vec<u16>)], lengths: &[usize]) -> Option<Vec<u8>> {
    let mut runs = runs.iter().peekable();
    let mut out = vec![];
    for &n in lengths {
        let mut strip: Vec<u16> = vec![];
        while let Some((odd, run)) = runs.peek() {
            let mut next = strip.clone();
            if let Some(&last) = next.last() {
                next.extend([last, run[0]]);
            }
            // Every other triangle of a strip is turned round
            if (next.len() % 2 == 1) != *odd {
                next.push(run[0]);
            }
            next.extend(run);
            if next.len() > n + 2 {
                break;
            }
            strip = next;
            runs.next();
        }
        let last = strip.last().copied().unwrap_or(0);
        strip.resize(n + 2, last);
        out.extend(strip.iter().flat_map(|i| i.to_le_bytes()));
    }
    runs.peek().is_none().then_some(out)
}

/// Harry's own knitting made good, and laid over the room there is in his texture for the sleeves.
fn paint(mut cloth: Vec<u8>) -> Vec<u8> {
    // It ends behind in a band, where the robes went over it, and has the crests in holes in it: all that is knitted
    // over with what is a few plaits further down
    let old = cloth.clone();
    let from = |x: usize, y: usize| old[(y * SIDE + x) * 4..][..3].to_vec();
    for (x, y) in (0..134).flat_map(|x| (5..35).map(move |y| (x, y))) {
        let hole = (23..53).contains(&x) || (83..115).contains(&x);
        let new = match y {
            5..13 if !(26..108).contains(&x) => from(x, y + 33),
            8..11 if hole => from(67, y),
            11.. if hole => from(x, y + 26),
            _ => continue,
        };
        cloth[(y * SIDE + x) * 4..][..3].copy_from_slice(&new);
    }
    let own = cloth.clone();
    let texel = |x: f32, y: f32, c: usize| {
        let get = |x: f32, y: f32| own[(y as usize * SIDE + x as usize) * 4 + c] as f32;
        let row = |y: f32| get(x.floor(), y) * (1.0 - x.fract()) + get(x.floor() + 1.0, y) * x.fract();
        row(y.floor()) * (1.0 - y.fract()) + row(y.floor() + 1.0) * y.fract()
    };
    let (from, to) = (&SLEEVE, &SLEEVE_AT);
    // Once round a sleeve, from the seam at 169, there are as many plaits as make them the size of those on him: seven,
    // all like the one in front, as the others have less light on them
    const TURN: f32 = 83.8;
    // A pixel more on each side: neighbours are looked at too when it is drawn
    for y in to.1.start as usize - 1..=to.1.end as usize {
        for x in to.0.start as usize - 1..=to.0.end as usize {
            let along = fit(x as f32 + 0.5, &to.0, &from.0).clamp(from.0.start, from.0.end);
            let round = fit(y as f32 + 0.5, &to.1, &from.1).clamp(from.1.start, from.1.end);
            // The front of a sleeve is at 230. Its plaits come from the front of him, but it is as dark behind as he is
            let away = (round - 230.0).abs();
            let shade = colour(&own, 67.0 + 64.0 * (away.min(TURN - away).max(0.0) / (TURN / 2.0)));
            let edge = from.0.end - along;
            let (column, row) = if edge < 11.0 {
                (67.0, 5.5 + edge * 0.445)
            } else {
                (63.0 + ((round - 169.0) / TURN * 7.0 * 9.26).rem_euclid(9.26), 36.0 + (along * 0.6185).rem_euclid(ROUND))
            };
            let is = colour(&own, column);
            for c in 0..3 {
                cloth[(y * SIDE + x) * 4 + c] = (texel(column, row, c) * shade[c] / is[c].max(1.0)) as u8;
            }
        }
    }
    cloth
}

/// The colour of his knitting about a column: it is darker towards the back.
fn colour(own: &[u8], column: f32) -> [f32; 3] {
    let x = column.clamp(8.0, 125.0) as usize;
    let mut sum = [0.0; 3];
    for (x, y) in (x - 4..=x + 4).flat_map(|x| (36..62).map(move |y| (x, y))) {
        (0..3).for_each(|c| sum[c] += own[(y * SIDE + x) * 4 + c] as f32);
    }
    sum.map(|c| c / (9.0 * 26.0))
}

fn halved(p: &[u8], side: usize) -> Vec<u8> {
    let half = side / 2;
    let sum = |x: usize, y: usize, c: usize| {
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| p[((2 * y + b) * side + 2 * x + a) * 4 + c] as u32).sum::<u32>()
    };
    (0..half * half * 4).map(|i| ((sum(i / 4 % half, i / 4 / half, i % 4) + 2) / 4) as u8).collect()
}

/// RGBA in rows to the console's BGRA in its own order, where the bits of x and y take turns.
fn swizzled(p: &[u8], side: usize) -> Vec<u8> {
    let mut out = vec![0; side * side * 4];
    let spread = |n: usize| (0..8).fold(0, |all, b| all | (n >> b & 1) << (2 * b));
    for (i, c) in p.chunks_exact(4).enumerate() {
        let at = (spread(i % side) | spread(i / side) << 1) * 4;
        out[at..at + 4].copy_from_slice(&[c[2], c[1], c[0], c[3]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_keep_the_way_round_and_the_length() {
        let runs = vec![(false, vec![0, 1, 2, 3]), (true, vec![4, 5, 6])];
        let raw = strips(&runs, &[12, 2]).unwrap();
        let index: Vec<u16> = raw.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        assert_eq!(index.len(), 14 + 4);
        let drawn: Vec<_> = (0..12)
            .map(|i| (i % 2, [index[i], index[i + 1], index[i + 2]]))
            .filter(|(_, t)| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            .collect();
        assert_eq!(drawn, [(0, [0, 1, 2]), (1, [1, 2, 3]), (1, [4, 5, 6])]);
        assert!(strips(&runs, &[3]).is_none());
    }

    #[test]
    #[ignore = "needs the game's files"]
    fn the_jumper_fits_in_the_room_of_the_robes() {
        let read = |n: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../game").join(n)).unwrap();
        let mut harry = read("harry.geo");
        let patches = dress(&harry, &read("BurChars.geo")).unwrap();
        for p in &patches {
            assert_eq!(p.was.len(), p.new.len());
            harry[p.at..p.at + p.new.len()].copy_from_slice(&p.new);
        }
        assert!(crate::geo::parse(&harry).is_some());
        // Each arm hangs on its own bones, the shoulder on the first of them, as his robes did
        let r = Reader(&harry);
        let robes = mesh(&r, "CLOAK_6").unwrap();
        let used = patches[0].new.len() / VERTEX;
        for v in (0..used).map(|i| vertex(&r, &robes, i).unwrap()).filter(|v| v.pos[0].abs() > 0.16) {
            let arm = if v.pos[0] > 0.0 { [55, 56, 57, 58] } else { [30, 70, 71, 72] };
            assert!(v.bones.iter().all(|(b, w)| *w == 0.0 || arm.contains(b) || *b == 14), "{v:?}");
        }
        if let Ok(to) = std::env::var("DRESSED") {
            std::fs::write(to, harry).unwrap();
        }
    }
}
