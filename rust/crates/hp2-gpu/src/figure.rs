//! Likenesses of the game's own characters and creatures, drawn from their models for the HUD's small pictures. The
//! models are the player's copy's; here is only how each one stands. Drawn once, without the graphics card.

use crate::geo::{self, Model, Texture};
use std::path::Path;

type V3 = [f32; 3];

/// Turns a part about a point: a jaw opened, an arm raised.
struct Bend {
    /// Beginning of the name of a model that turns whole, or else the bones of the skeleton whose flesh does.
    model: &'static str,
    bones: &'static [u8],
    at: V3,
    axis: V3,
    degrees: f32,
}

/// Something from another place put on it: a hat, a branch.
struct Extra {
    /// Empty for the figure's own.
    file: &'static str,
    model: &'static str,
    at: V3,
    /// Degrees about y, x and z.
    turn: V3,
    size: f32,
    /// How far its far end, along z, is bent up.
    curl: f32,
}

struct Figure {
    name: &'static str,
    file: &'static str,
    /// Beginnings of the names of the models it is made of.
    models: &'static [&'static str],
    bends: &'static [Bend],
    extras: &'static [Extra],
    /// Models that are of another colour: beginning of the name, colour.
    dyes: &'static [(&'static str, V3)],
    /// Degrees about y, x and z. At 0 it faces us.
    turn: V3,
    /// The point in the middle of the picture, and how much of the world is seen there from side to side.
    centre: V3,
    span: f32,
    /// Where that point is in the picture, across and down.
    at: [f32; 2],
    /// Left for right.
    mirrored: bool,
    /// How much brighter than its textures.
    light: f32,
    /// How much of the colours that the level's light left on it is kept.
    painted: f32,
    /// Where the main light is, as we see it: right, up, away from us.
    key: V3,
    /// What shines by itself: point, how wide, colour.
    glows: &'static [(V3, f32, V3)],
    /// A point and a distance: what is nearer to it may stand out of the picture's frame. The extras always may.
    out: (V3, f32),
}

const PLAIN: Figure =
    Figure { name: "", file: "", models: &[""], bends: &[], extras: &[], dyes: &[], turn: [0.0; 3], centre: [0.0; 3], span: 1.0, at: [0.5; 2], mirrored: false, light: 1.0, painted: 1.0, key: [-0.5, 0.75, -0.6], glows: &[], out: ([0.0; 3], 0.0) };

/// One of the Willow's, which the game keeps apart from the tree: from where, at what angle to the ground, how long.
const fn branch(at: V3, up: f32, size: f32) -> Extra {
    Extra { file: "", model: "WRL_LARGEBRANCH", at, turn: [0.0, up, 0.0], size, curl: 0.03 }
}

#[rustfmt::skip]
const FIGURES: &[Figure] = &[
    Figure {
        name: "aragog", file: "Aragog_Spider.geo", turn: [-32.0, -12.0, 0.0], centre: [0.0, 0.95, -1.3], span: 1.5, at: [0.39, 0.53], light: 1.35, painted: 0.5,
        glows: &[([-0.124, 1.32, -1.1], 0.14, [0.1, 0.5, 0.5]), ([0.124, 1.32, -1.1], 0.16, [0.1, 0.5, 0.5])],
        out: ([0.0, 0.7, -1.6], 0.68), ..PLAIN
    },
    Figure {
        name: "gargoyle", file: "Gargoyle.geo", models: &["BODY", "WINGS", "HORNS", "EYES", "EARS"], turn: [-20.0, -16.0, 16.0], centre: [0.0, 3.4, -0.4], span: 0.84, at: [0.45, 0.46], light: 0.85, painted: 0.4, key: [-0.3, 0.5, -1.0],
        glows: &[([-0.1, 3.44, -0.5], 0.08, [1.0, 0.16, 0.06]), ([0.1, 3.44, -0.5], 0.08, [1.0, 0.16, 0.06])],
        out: ([0.0, 3.4, -0.85], 0.56), ..PLAIN
    },
    Figure {
        name: "gnome", file: "Gnome.geo", models: &["BODY"], turn: [55.0, 6.0, 0.0], centre: [0.0, 0.59, -0.05], span: 0.42, at: [0.45, 0.43], painted: 0.6, key: [-0.6, 0.5, -0.9],
        bends: &[Bend { model: "", bones: &[24, 25, 26, 28, 29, 31, 34], at: [0.17, 0.33, 0.03], axis: [0.688, 0.231, 0.688], degrees: 112.0 }],
        out: ([0.08, 0.55, -0.08], 0.27), ..PLAIN
    },
    Figure {
        name: "washer", file: "washer.geo", models: &["BODY", "SIDE", "DOOR", "DRUM", "LID", "TRAY"], turn: [36.0, -20.0, 4.0], centre: [0.0, 0.52, 0.0], span: 1.45, at: [0.5, 0.52], light: 0.85, key: [-0.2, 0.6, -1.0], mirrored: true,
        bends: &[
            Bend { model: "DOOR", bones: &[], at: [0.32, 0.0, -0.44], axis: [0.0, 1.0, 0.0], degrees: -103.0 },
            Bend { model: "LID", bones: &[], at: [0.0, 1.0, 0.41], axis: [1.0, 0.0, 0.0], degrees: 7.0 },
        ],
        out: ([0.0, 0.5, 0.0], 9.0), ..PLAIN
    },
    Figure {
        name: "basilisk", file: "Basilisk.geo", models: &["BODY", "EYE"], turn: [-50.0, -8.0, 0.0], centre: [0.0, 0.6, -10.5], span: 2.55, at: [0.47, 0.45], light: 1.15,
        glows: &[([-0.45, 0.81, -11.1], 0.15, [0.7, 0.35, 0.05])],
        out: ([0.0, 0.5, -11.0], 1.7), ..PLAIN
    },
    Figure {
        name: "bookcase", file: "Bookcase.geo", models: &["BOOKCASE", "BOOKS"], turn: [-8.0, -22.0, -6.0], centre: [0.0, 2.2, 0.0], span: 2.15, at: [0.5, 0.42], light: 1.25, painted: 0.7, key: [-0.5, 0.25, -1.0],
        out: ([0.0, 2.4, 0.0], 9.0), ..PLAIN
    },
    Figure {
        name: "gytrash", file: "Gytrash.geo", models: &["BODY", "SPINES"], turn: [-24.0, 8.0, 0.0], centre: [0.0, 0.95, -0.7], span: 0.37, at: [0.49, 0.45], painted: 0.0,
        bends: &[Bend { model: "", bones: &[19, 20], at: [0.0, 0.96, -0.55], axis: [1.0, 0.0, 0.0], degrees: -15.0 }],
        out: ([0.0, 0.92, -0.78], 0.32), ..PLAIN
    },
    Figure {
        name: "bowtruckle", file: "Bowtruckle.geo", models: &["BODY"], turn: [-52.0, -2.0, 0.0], centre: [0.0, 0.7, -0.06], span: 0.38, at: [0.44, 0.44], light: 0.8,
        glows: &[([-0.085, 0.692, -0.118], 0.045, [1.0, 0.3, 0.0])],
        out: ([0.0, 0.7, -0.12], 0.16), ..PLAIN
    },
    Figure {
        name: "willow", file: "Whomping.geo", models: &["WWA_WILLOW"], turn: [270.0, -5.0, 0.0], centre: [27.0, 18.0, 31.0], span: 50.0, at: [0.42, 0.46], light: 1.0, painted: 0.35, key: [-0.4, 0.5, -1.0],
        extras: &[
            branch([27.0, 27.6, 42.1], 125.0, 1.3),
            branch([27.0, 27.6, 35.9], 108.0, 1.6),
            branch([27.0, 29.8, 31.4], 92.0, 1.6),
            branch([27.0, 27.4, 20.0], 62.0, 1.5),
            branch([27.0, 25.4, 28.3], 80.0, 1.7),
            branch([27.0, 17.4, 40.3], 135.0, 1.2),
            branch([27.0, 18.8, 37.6], 118.0, 1.5),
            branch([27.0, 26.0, 20.5], 75.0, 1.4),
            branch([27.0, 27.0, 33.0], 100.0, 1.7),
            branch([27.0, 20.0, 24.0], 50.0, 1.3),
        ],
        out: ([27.0, 20.0, 31.0], 27.0), ..PLAIN
    },
    Figure {
        name: "dumbledore", file: "Dumble.geo", models: &["BODY", "DUM_HEAD", "HAIR", "EYE", "HAND"], turn: [-28.0, 0.0, 0.0], centre: [0.0, 1.6, 0.0], span: 0.57, at: [0.48, 0.52], key: [-0.5, 0.35, -1.0],
        bends: &[Bend { model: "", bones: &[57, 59, 60, 62, 63, 65, 66], at: [-0.46, 1.28, 0.02], axis: [0.659, -0.703, 0.267], degrees: 122.0 }],
        ..PLAIN
    },
    Figure {
        name: "wizard", file: "Dumble.geo", models: &["BODY", "DUM_HEAD", "HAIR", "EYE"], turn: [0.0, 0.0, 0.0], centre: [0.0, 1.8, 0.0], span: 1.2, light: 1.15, key: [-0.4, 0.3, -1.0],
        extras: &[Extra { file: "Dada.geo", model: "MSC_HATGREY", at: [0.0, 1.83, 0.0], turn: [0.0, 8.0, 0.0], size: 0.66, curl: 0.0 }],
        dyes: &[("MSC_HATGREY", [0.16, 0.24, 0.85]), ("BODY", [0.6, 0.25, 0.9])],
        out: ([0.0, 1.66, 0.0], 0.36), ..PLAIN
    },
    Figure { name: "hooch", file: "Hooch.geo", models: &["BODY", "HCH_HEAD", "HAIR", "EYE"], turn: [-34.0, -3.0, 0.0], centre: [0.0, 1.56, 0.0], span: 0.5, light: 1.1, key: [-0.4, 0.3, -1.0], ..PLAIN },
    Figure { name: "seeker", file: "HaryQuid.geo", models: &["HQ1_HEAD", "HAIR", "EYE", "BODY_14", "Q_CLOAK", "SPECS"], turn: [-28.0, 0.0, 0.0], centre: [0.0, 1.265, -0.03], span: 0.35, light: 1.2, key: [-0.1, 0.2, -1.0], ..PLAIN },
    Figure { name: "harry", file: "harry.geo", models: &["BODY", "CLOAK", "HEADMESH", "HAIR", "EYE", "SPECSZ", "HAND", "SLEEVE"], turn: [0.0, -4.0, 0.0], centre: [0.0, 0.7, 0.0], span: 1.6, light: 1.25, key: [-0.4, 0.3, -1.0], out: ([0.0, 0.7, 0.0], 9.0), ..PLAIN },
];

/// Each pixel is this many times this many points.
const FINE: usize = 3;
/// Across the picture the light sees, for the shadows.
const SHADE: usize = 1024;
/// How far the eye is, in spans.
const AWAY: f32 = 3.0;

/// All of it, and only what may stand out of the frame; `None` without the model. `side` x `side`, RGBA with
/// premultiplied alpha.
pub fn draw(game: &Path, name: &str, side: usize) -> Option<[Vec<u8>; 2]> {
    let f = FIGURES.iter().find(|f| f.name == name)?;
    render(game, f, side)
}

fn turned_all(v: V3, turn: V3) -> V3 {
    let v = turned(v, [0.0, 1.0, 0.0], turn[0]);
    turned(turned(v, [1.0, 0.0, 0.0], turn[1]), [0.0, 0.0, 1.0], turn[2])
}

/// The figure's own models and what is put on them, where it is put.
fn load(game: &Path, f: &Figure) -> Option<Vec<(Vec<Texture>, Vec<Model>)>> {
    let read = |file: &str| geo::parse(&std::fs::read(game.join(file)).ok()?);
    let own = read(f.file)?;
    let mut all = Vec::new();
    for e in f.extras {
        let mut geo = read(if e.file.is_empty() { f.file } else { e.file })?;
        geo.models.retain(|m| m.name.starts_with(e.model));
        for v in geo.models.iter_mut().flat_map(|m| &mut m.vertices) {
            let mut p = v.pos;
            p[1] += e.curl * p[2] * p[2];
            let p = turned_all(p, e.turn);
            v.pos = std::array::from_fn(|i| p[i] * e.size + e.at[i]);
            v.normal = turned_all(v.normal, e.turn);
        }
        all.push((geo.textures, geo.models));
    }
    let models = own.models.into_iter().filter(|m| f.models.iter().any(|name| m.name.starts_with(name))).collect();
    all.push((own.textures, models));
    Some(all)
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn distance(a: V3, b: V3) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn unit(a: V3) -> V3 {
    let k = 1.0 / dot(a, a).sqrt().max(1e-9);
    a.map(|v| v * k)
}

/// About a unit axis (Rodrigues).
fn turned(p: V3, axis: V3, degrees: f32) -> V3 {
    let (s, c) = degrees.to_radians().sin_cos();
    let cross = [axis[1] * p[2] - axis[2] * p[1], axis[2] * p[0] - axis[0] * p[2], axis[0] * p[1] - axis[1] * p[0]];
    let along = dot(axis, p) * (1.0 - c);
    std::array::from_fn(|i| p[i] * c + cross[i] * s + axis[i] * along)
}

struct Point {
    /// As we see it, from the middle of the picture, in spans: right, up, away from us.
    at: V3,
    normal: V3,
    uv: [f32; 2],
    color: V3,
    out: f32,
}

/// What a point of the picture shows.
#[derive(Clone, Copy, Default)]
struct Spot {
    /// One over the distance; 0 where there is nothing.
    near: f32,
    at: V3,
    normal: V3,
    color: V3,
    out: bool,
}

/// Each point of an `n` x `n` picture in a triangle of (across, down, nearness), with its three weights and nearness.
fn fill(n: usize, [a, b, c]: [V3; 3], mut put: impl FnMut(usize, V3, f32)) {
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-6 {
        return;
    }
    let range = |k: usize| (a[k].min(b[k]).min(c[k]).max(0.0) as usize)..(a[k].max(b[k]).max(c[k]).ceil().clamp(0.0, n as f32) as usize);
    for y in range(1) {
        for x in range(0) {
            let edge = |p: V3, q: V3| ((q[0] - p[0]) * (y as f32 + 0.5 - p[1]) - (q[1] - p[1]) * (x as f32 + 0.5 - p[0])) / area;
            let w = [edge(b, c), edge(c, a), edge(a, b)];
            if w.iter().all(|w| *w >= 0.0) {
                put(y * n + x, w, dot(w, [a[2], b[2], c[2]]));
            }
        }
    }
}

fn render(game: &Path, f: &Figure, side: usize) -> Option<[Vec<u8>; 2]> {
    let parts = load(game, f)?;
    let n = side * FINE;
    let face = |v: V3| {
        let v = turned_all(v, f.turn);
        [if f.mirrored { -v[0] } else { v[0] }, v[1], v[2]]
    };
    let place = |p: V3| face([0, 1, 2].map(|i| (p[i] - f.centre[i]) / f.span));
    let seen = |p: V3| {
        let near = AWAY / (AWAY + p[2]).max(0.05);
        [(f.at[0] + p[0] * near) * n as f32, (f.at[1] - p[1] * near) * n as f32, near]
    };
    // From the light, twice as much as we see and from every distance
    let key = unit(f.key);
    let across = unit([key[2], 0.0, -key[0]]);
    let up = [across[1] * key[2] - across[2] * key[1], across[2] * key[0] - across[0] * key[2], across[0] * key[1] - across[1] * key[0]];
    let lit = |p: V3| [(0.5 + dot(p, across) / 2.0) * SHADE as f32, (0.5 + dot(p, up) / 2.0) * SHADE as f32, dot(p, key)];

    let mut spots = vec![Spot::default(); n * n];
    let mut shade = vec![f32::MIN; SHADE * SHADE];
    for (part, textures, m) in parts.iter().enumerate().flat_map(|(i, (textures, models))| models.iter().map(move |m| (i, textures, m))) {
        let extra = part < f.extras.len();
        let dye = f.dyes.iter().find(|d| m.name.starts_with(d.0));
        let points: Vec<Point> = m
            .vertices
            .iter()
            .map(|v| {
                let (mut p, mut nm) = (v.pos, v.normal);
                for b in f.bends {
                    let whole = !b.model.is_empty() && m.name.starts_with(b.model);
                    let share: f32 = if whole { 1.0 } else { v.bones.iter().filter(|w| b.bones.contains(&w.0)).map(|w| w.1).sum() };
                    if share > 0.0 {
                        let axis = unit(b.axis);
                        let to = turned(std::array::from_fn(|i| p[i] - b.at[i]), axis, b.degrees);
                        p = std::array::from_fn(|i| p[i] + (to[i] + b.at[i] - p[i]) * share);
                        nm = turned(nm, axis, b.degrees * share);
                    }
                }
                let color = [0, 1, 2].map(|i| 1.0 + (v.color[i] as f32 / 127.0 - 1.0) * f.painted);
                Point { at: place(p), normal: face(nm), uv: v.uv, color, out: if extra { 0.0 } else { distance(p, f.out.0) } }
            })
            .collect();
        for s in &m.strips {
            let cloth = s.texture.and_then(|t| textures.get(t));
            for t in &s.triangles {
                let t = t.map(|i| &points[i as usize]);
                let mix = |w: V3, g: &dyn Fn(&Point) -> f32| w[0] * g(t[0]) + w[1] * g(t[1]) + w[2] * g(t[2]);
                let texel = |w: V3| cloth.map_or([1.0; 4], |c| sample(c, mix(w, &|p| p.uv[0]), mix(w, &|p| p.uv[1])));
                fill(SHADE, t.map(|p| lit(p.at)), |i, w, near| {
                    if near > shade[i] && texel(w)[3] >= 0.5 {
                        shade[i] = near;
                    }
                });
                let corners = t.map(|p| seen(p.at));
                fill(n, corners, |i, w, near| {
                    if near <= spots[i].near {
                        return;
                    }
                    let w = std::array::from_fn(|i| w[i] * corners[i][2] / near);
                    let tex = texel(w);
                    if tex[3] >= 0.5 {
                        let v3 = |g: fn(&Point) -> V3| [0, 1, 2].map(|i| mix(w, &|p| g(p)[i]));
                        let color = v3(|p| p.color);
                        let color = [0, 1, 2].map(|i| tex[i] * color[i]);
                        spots[i] = Spot {
                            near,
                            at: v3(|p| p.at),
                            normal: unit(v3(|p| p.normal)),
                            color: dye.map_or(color, |d| d.1.map(|v| v * (0.25 + dot(color, [0.3, 0.59, 0.11])))),
                            out: mix(w, &|p| p.out) <= f.out.1,
                        };
                    }
                });
            }
        }
    }

    // How much of the main light comes to a point, soft at the shadow's edge
    let sun = |p: V3| {
        let [x, y, near] = lit(p);
        let open = |dx: i32, dy: i32| {
            let (x, y) = (x as i32 + dx * 3, y as i32 + dy * 3);
            let inside = (0..SHADE as i32).contains(&x) && (0..SHADE as i32).contains(&y);
            !inside || shade[y as usize * SHADE + x as usize] < near + 0.012
        };
        (-2..=2).flat_map(|y| (-2..=2).map(move |x| (x, y))).filter(|(x, y)| open(*x, *y)).count() as f32 / 25.0
    };
    // How shut in by what is around it
    let hollow = |i: usize| {
        let (x, y, z) = ((i % n) as f32, (i / n) as f32, spots[i].at[2]);
        let shut = |k: i32| {
            let (s, c) = (k as f32 * 2.4).sin_cos();
            let r = (0.008 + 0.0045 * k as f32) * n as f32;
            let (x, y) = (x + c * r, y + s * r);
            if x < 0.0 || y < 0.0 || x >= n as f32 || y >= n as f32 {
                return 0.0;
            }
            let o = &spots[y as usize * n + x as usize];
            let d = z - o.at[2];
            if o.near > 0.0 && d > 0.006 { (1.0 - d / 0.25).max(0.0) } else { 0.0 }
        };
        (0..16).map(shut).sum::<f32>() / 16.0
    };
    let inks: Vec<V3> = (0..n * n)
        .map(|i| {
            let p = &spots[i];
            if p.near == 0.0 {
                return [0.0; 3];
            }
            let to = |l: V3| dot(p.normal, unit(l)).max(0.0);
            // Sunlight warm, the sky's cold, and an edge of light from behind
            let sun = to(key) * sun(p.at);
            let rim = (1.0 + p.normal[2]).clamp(0.0, 1.0).powi(3) * (0.3 + to([0.8, 0.5, 0.3]));
            // A dark line where something stands before it
            let (step, behind) = (n / 150, |o: usize| spots.get(o).is_some_and(|o| o.near > 0.0 && p.at[2] - o.at[2] > 0.03));
            let line = [i + step, i.wrapping_sub(step), i + step * n, i.wrapping_sub(step * n)].into_iter().any(behind);
            let dim = (1.0 - 0.8 * hollow(i)) * if line { 0.45 } else { 1.0 };
            let light = |warm: f32, cold: f32| (warm * 1.25 * sun + cold * (0.46 + 0.14 * p.normal[1])) * dim + 0.45 * rim;
            let lights = [light(1.04, 0.92), light(1.0, 1.0), light(0.92, 1.14)];
            let c = [0, 1, 2].map(|i| p.color[i] * lights[i] * f.light);
            let grey = dot(c, [0.3, 0.59, 0.11]);
            // More colour, darker darks and brighter lights
            c.map(|v| {
                let v = (grey + (v - grey) * 1.2).clamp(0.0, 1.0);
                v + (v * v * (3.0 - 2.0 * v) - v) * 0.45
            })
        })
        .collect();
    let open = |at: &V3| {
        let inside = (0.0..n as f32).contains(&at[0]) && (0.0..n as f32).contains(&at[1]);
        inside && spots[at[1] as usize * n + at[0] as usize].near < at[2] * 1.02
    };
    let inks = sharpened(inks, &spots, n);
    let glows = f.glows.iter().map(|(p, wide, color)| (seen(place(*p)), wide / f.span * n as f32, color));
    let glows: Vec<_> = glows.filter(|g| open(&g.0)).collect();
    let shine = |i: usize| -> V3 {
        let mut sum = [0.0; 3];
        for (at, wide, color) in &glows {
            let d = (((i % n) as f32 - at[0]).powi(2) + ((i / n) as f32 - at[1]).powi(2)) / (wide * wide);
            let k = (-4.0 * d).exp() * 0.75 + (-60.0 * d).exp() * 1.3;
            (0..3).for_each(|c| sum[c] += color[c] * k);
        }
        sum
    };
    let picture = |all: bool| {
        let mut out = Vec::with_capacity(side * side * 4);
        for i in 0..side * side {
            let mut sum = [0f32; 4];
            let points = (0..FINE * FINE).map(|k| (i / side * FINE + k / FINE) * n + i % side * FINE + k % FINE);
            for at in points.filter(|at| spots[*at].near > 0.0 && (all || spots[*at].out)) {
                let glow = shine(at);
                (0..3).for_each(|c| sum[c] += 1.0 - (1.0 - inks[at][c]) * (1.0 - glow[c]).max(0.0));
                sum[3] += 1.0;
            }
            out.extend(sum.map(|v| (v * 255.0 / (FINE * FINE) as f32).round() as u8));
        }
        out
    };
    spots.iter().any(|p| p.near > 0.0).then(|| [picture(true), picture(false)])
}

/// Its small things stand out more: each point goes farther from the mean of what is around it.
fn sharpened(inks: Vec<V3>, spots: &[Spot], n: usize) -> Vec<V3> {
    let mut mean: Vec<[f32; 4]> = inks.iter().zip(spots).map(|(c, p)| if p.near > 0.0 { [c[0], c[1], c[2], 1.0] } else { [0.0; 4] }).collect();
    // Along the rows and turned over, so both ways
    for _ in 0..2 {
        mean = (0..n * n)
            .map(|i| {
                let (x, y) = (i / n, i % n);
                (x.saturating_sub(n / 80)..(x + n / 80 + 1).min(n)).fold([0.0; 4], |s, x| std::array::from_fn(|c| s[c] + mean[y * n + x][c]))
            })
            .collect();
    }
    let sharp = |(c, m): (V3, &[f32; 4])| std::array::from_fn(|i| (c[i] + (c[i] - m[i] / m[3].max(1.0)) * 0.7).clamp(0.0, 1.0));
    inks.into_iter().zip(&mean).map(sharp).collect()
}

fn sample(t: &Texture, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (t.width as i64, t.height as i64);
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let mut out = [0.0; 4];
    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let at = (y.floor() as i64 + dy).rem_euclid(h) * w + (x.floor() as i64 + dx).rem_euclid(w);
        for (o, p) in out.iter_mut().zip(&t.pixels[at as usize * 4..]) {
            *o += *p as f32 / 255.0 * k;
        }
    }
    out
}
