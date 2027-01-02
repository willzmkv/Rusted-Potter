struct Globals {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    // World ray through a point of the screen: right, up (scaled by the field of view), forward.
    right: vec4<f32>,   // w: the lightning, 0 to 1
    up: vec4<f32>,      // w: which stroke it is
    forward: vec4<f32>,
    eye: vec4<f32>,   // w: seconds
    moon: vec4<f32>,  // direction to it
    car: vec4<f32>,   // where it is; w: how lit its lamps are
};
struct Model {
    turn: mat4x4<f32>,
    // x: 0 the grounds, with their light painted on; 1 the car, lit here
    kind: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_smp: sampler_comparison;
@group(1) @binding(0) var<uniform> m: Model;
@group(2) @binding(0) var tex: texture_2d<f32>;
@group(2) @binding(1) var smp: sampler;

@vertex
fn shadow_vs(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    return g.view_proj * vec4<f32>(pos, 1.0);
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
fn clouds(p: vec2<f32>) -> f32 {
    var q = p;
    var sum = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i++) {
        sum += a * noise(q);
        q = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * q + vec2<f32>(3.1, 1.7);
        a *= 0.5;
    }
    return sum;
}

// Where the storm's strokes come down: over the hills to the left, or behind the castle.
fn stroke_way() -> vec3<f32> {
    let side = hash(vec2<f32>(g.up.w, 3.7)) * 1.9 - 1.15;
    return normalize(normalize(g.forward.xyz) + normalize(g.right.xyz) * side * 0.6 + vec3<f32>(0.0, 0.16, 0.0));
}

fn night(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, -0.2, 1.0);
    let glow = pow(max(dot(dir, g.moon.xyz), 0.0), 4.0);
    return mix(vec3<f32>(0.075, 0.1, 0.18), vec3<f32>(0.012, 0.018, 0.05), smoothstep(-0.05, 0.5, up))
        + vec3<f32>(0.02, 0.03, 0.055) * glow
        + vec3<f32>(0.2, 0.24, 0.36) * g.right.w * pow(max(dot(dir, stroke_way()), 0.0), 6.0);
}

// The bank of mist over the lake and round the foot of the castle's rock: walked through, so that it has billows,
// covers where the models meet and lets towers and hilltops stand out of it.
const MIST_TOP: f32 = 96.0;
fn mist_at(p: vec3<f32>, t: f32) -> f32 {
    let q = vec2<f32>(p.x * 0.021 + t * 0.045, p.z * 0.021 - t * 0.075);
    let billow = noise(q + p.y * 0.05) * 0.6 + noise(q * 2.7 - vec2<f32>(t * 0.07, t * 0.03) + p.y * 0.09) * 0.4;
    // Higher round the rock than over the water in front, and fuller under the right-hand towers where the cliff drops off
    let top = 40.0 + 13.0 * smoothstep(-190.0, -70.0, p.x) + 22.0 * smoothstep(25.0, -55.0, p.z) + 26.0 * (billow - 0.5);
    return smoothstep(top + 13.0, top - 9.0, p.y) * (0.14 + 2.4 * billow * billow);
}

fn mist_transmit(world: vec3<f32>, pixel: vec2<f32>) -> vec2<f32> {
    let ray = world - g.eye.xyz;
    let far = length(ray);
    let dir = ray / max(far, 0.001);
    let t = g.eye.w;
    // Only the part of the way below the bank's top is walked
    var begin = 0.0;
    var to = min(far, 900.0);
    if (g.eye.y > MIST_TOP) {
        begin = select(to, min((MIST_TOP - g.eye.y) / dir.y, to), dir.y < -1e-4);
    } else if (dir.y > 1e-4) {
        to = min(to, (MIST_TOP - g.eye.y) / dir.y);
    }
    var optical = 0.0;
    if (to > begin) {
        // An even pattern, which the eye takes for smooth where chance would show as grain
        let jitter = 0.25 + 0.5 * fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))));
        let span = (to - begin) / (28.0 * 28.0);
        // Steps grow with the way: fine ahead of the camera, coarse at the hills
        for (var i = 0; i < 28; i++) {
            let fi = f32(i);
            let near_end = begin + span * (fi * fi);
            let step = span * (2.0 * fi + 1.0);
            let p = g.eye.xyz + dir * (near_end + step * jitter);
            optical += mist_at(p, t) * step;
            if (optical > 310.0) { break; }
        }
    }
    return vec2<f32>(exp(-far * 0.0011), exp(-optical * 0.021));
}

fn misted_with(color: vec3<f32>, world: vec3<f32>, transmit: vec2<f32>) -> vec3<f32> {
    let ray = world - g.eye.xyz;
    let far = length(ray);
    let dir = ray / max(far, 0.001);
    let t = g.eye.w;
    let open = transmit.x;
    let clear = transmit.y;
    let air = night(vec3<f32>(dir.x, max(dir.y, 0.02), dir.z));
    var hazed = mix(air, color, open);
    // Push the hills behind Hogwarts (far > 355) back with cool aerial perspective so the castle pops forward
    // and the sharp cliff/pine seams on the far mountain models soften into the valley haze.
    let beyond = smoothstep(340.0, 560.0, far);
    if (beyond > 0.001) {
        let low_band = 1.0 - smoothstep(55.0, 185.0, world.y);
        let depth_air = mix(vec3<f32>(0.095, 0.125, 0.205), vec3<f32>(0.036, 0.052, 0.105), smoothstep(0.02, 0.38, dir.y))
            + vec3<f32>(0.04, 0.05, 0.08) * pow(max(dot(dir, g.moon.xyz), 0.0), 3.0)
            + vec3<f32>(0.09, 0.11, 0.16) * g.right.w;
        let lum = dot(hazed, vec3<f32>(0.3, 0.55, 0.15));
        let distant = mix(hazed, vec3<f32>(lum), beyond * 0.6);
        hazed = mix(distant, depth_air, clamp(beyond * (0.5 + 0.36 * low_band), 0.0, 0.84));
    }
    let bank = vec3<f32>(0.14, 0.19, 0.30) * (0.75 + 0.55 * pow(max(dot(dir, g.moon.xyz), 0.0), 2.5))
        + vec3<f32>(0.13, 0.16, 0.22) * g.right.w;
    var haze_add = vec3<f32>(0.0);
    if (clear < 0.9999) {
        // Soft diagonal moonbeams drifting through the valley haze behind Hogwarts + warm castle amber bounce.
        let beam_mask = (1.0 - clear) * smoothstep(-0.08, 0.22, dir.y);
        if (beam_mask > 0.0001) {
            let beam_uv = vec2<f32>(dot(dir, vec3<f32>(0.82, 0.57, 0.0)) * 5.2 + t * 0.018, dir.y * 1.6);
            let shaft = pow(noise(beam_uv) * 0.65 + noise(beam_uv * 2.1 - t * 0.025) * 0.35, 2.2);
            let moon_align = pow(max(dot(dir, g.moon.xyz), 0.0), 3.0);
            haze_add += vec3<f32>(0.16, 0.22, 0.36) * shaft * (0.28 + 0.9 * moon_align) * beam_mask;
        }
        let castle_dir = normalize(vec3<f32>(25.0, 82.0, 18.0) - g.eye.xyz);
        haze_add += vec3<f32>(0.22, 0.13, 0.05) * pow(max(dot(dir, castle_dir), 0.0), 9.0) * (1.0 - clear) * 0.55;
    }
    return mix(bank, hazed, clear) + haze_add;
}

fn misted(color: vec3<f32>, world: vec3<f32>, glows: bool, pixel: vec2<f32>) -> vec3<f32> {
    let transmit = mist_transmit(world, pixel);
    // Light is only dimmed on its way
    if (glows) { return color * (transmit.x * transmit.y); }
    return misted_with(color, world, transmit);
}

// Cinematic Harry Potter night grade: deep sapphire-teal shadows, luminous silver-blue midtones, rich warm highlights.
fn graded(c: vec3<f32>) -> vec3<f32> {
    let grey = max(dot(c, vec3<f32>(0.3, 0.55, 0.15)), 0.0001);
    let full = max(mix(vec3<f32>(grey), c, 1.32), vec3<f32>(0.0));
    let lifted = full * clamp(pow(grey / 0.13, 0.48), 0.56, 1.52);
    let shadow_t = 1.0 - smoothstep(0.02, 0.28, grey);
    let high_t = smoothstep(0.28, 0.85, grey);
    return max(lifted * mix(vec3<f32>(1.0), vec3<f32>(0.88, 0.97, 1.14), shadow_t * 0.55)
        * mix(vec3<f32>(1.0), vec3<f32>(1.08, 1.02, 0.92), high_t * 0.4), vec3<f32>(0.0));
}

// 4-tap PCF moon shadow sampled from the baked Hogwarts Castle depth map.
fn moon_shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let sc = g.light_view_proj * vec4<f32>(world + normal * 0.55, 1.0);
    let uv = vec2<f32>(sc.x * 0.5 + 0.5, 0.5 - sc.y * 0.5);
    if (uv.x < 0.005 || uv.x > 0.995 || uv.y < 0.005 || uv.y > 0.995 || sc.z <= 0.0 || sc.z >= 1.0) {
        return 1.0;
    }
    let texel = 1.0 / 2048.0;
    let z = sc.z - 0.0018;
    let s0 = textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2<f32>(-0.7, -0.4) * texel, z);
    let s1 = textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2<f32>(0.7, -0.4) * texel, z);
    let s2 = textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2<f32>(-0.4, 0.7) * texel, z);
    let s3 = textureSampleCompareLevel(shadow_map, shadow_smp, uv + vec2<f32>(0.4, 0.7) * texel, z);
    return (s0 + s1 + s2 + s3) * 0.25;
}

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

@vertex
fn vs(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>,
      @location(3) color: vec4<f32>) -> Varying {
    var out: Varying;
    out.world = (m.turn * vec4<f32>(pos, 1.0)).xyz;
    out.clip = g.view_proj * vec4<f32>(out.world, 1.0);
    out.normal = (m.turn * vec4<f32>(normal, 0.0)).xyz;
    out.uv = uv;
    out.color = color;
    return out;
}

// The builder's mark on the walls that have windows in their picture.
fn windowed(i: Varying) -> bool {
    return i.color.a < 0.002 && m.kind.x < 0.5;
}

fn lit(i: Varying, base: vec3<f32>) -> vec3<f32> {
    let flash = g.right.w;
    let from_flash = -stroke_way();
    if (m.kind.x > 0.5) {
        let n = normalize(i.normal);
        let moon = max(dot(n, g.moon.xyz), 0.0);
        let sky = 0.5 + 0.5 * n.y;
        return base * (vec3<f32>(0.17, 0.2, 0.27) * (0.45 + 0.65 * sky) + vec3<f32>(0.34, 0.4, 0.5) * moon)
            + base * vec3<f32>(0.42, 0.48, 0.62) * flash * (0.25 + 0.7 * max(-dot(n, from_flash), 0.0));
    }
    // Keep sharp 90-degree castle corners/battlements flat while smoothing curved tower cylinders.
    let n_flat = normalize(cross(dpdx(i.world), dpdy(i.world)));
    let n_raw = normalize(i.normal + vec3<f32>(0.0, 1e-5, 0.0));
    let n_geo = select(-n_raw, n_raw, dot(n_raw, n_flat) >= 0.0);
    let crease = smoothstep(0.68, 0.88, abs(dot(n_geo, n_flat)));
    let n = select(n_flat, normalize(mix(n_flat, n_geo, crease)), dot(i.normal, i.normal) > 0.01);
    let face = select(-n, n, dot(n, g.eye.xyz - i.world) > 0.0);
    let to_eye = normalize(g.eye.xyz - i.world);
    let key = g.moon.xyz;
    let wrap = max((dot(face, key) + 0.32) / 1.32, 0.0);
    let half_v = normalize(key + to_eye);
    let half_dot = max(dot(face, half_v), 0.0);
    var shadow = 0.28;
    if (wrap > 0.0 || half_dot > 0.0) {
        shadow = 0.28 + 0.72 * moon_shadow(i.world, face);
    }
    // On a wall with windows the torch's colour goes to the panes (`panes`), and its stone keeps only a trace of it
    let torch = smoothstep(0.08, 0.34, i.color.r - i.color.b) * select(0.32, 0.04, windowed(i));
    let raw_col = mix(i.color.rgb, vec3<f32>(min(i.color.r, i.color.b)), select(0.0, 1.0, windowed(i)));
    let light = mix(vec3<f32>(0.42), raw_col, 0.45) * 1.9;
    let painted = base * light / (0.62 + 0.58 * light);
    let grey = dot(painted, vec3<f32>(0.3, 0.55, 0.15));
    let ambient = 0.2 + 0.12 * max(face.y, 0.0);
    let direct = 0.58 * wrap * shadow;
    // Wet storm-stone sheen and moonlit rim light so towers and roofs have volume instead of looking dry/flat.
    let sheen = pow(half_dot, 18.0) * shadow * (0.08 + 0.2 * max(face.y, 0.0));
    let rim = pow(1.0 - max(dot(face, to_eye), 0.0), 3.0) * (0.25 + 0.75 * max(face.y, 0.0)) * 0.22;
    let stone = mix(vec3<f32>(grey), painted, 0.5) * vec3<f32>(0.92, 1.08, 1.42) * (ambient + direct)
        + vec3<f32>(0.46, 0.58, 0.82) * (sheen + rim);
    let struck = mix(vec3<f32>(grey), painted, 0.3) * vec3<f32>(1.1, 1.3, 1.8) * flash * (0.14 + 0.8 * max(-dot(face, from_flash), 0.0));
    // Where a torch was painted, its own warm amber glow
    return mix(stone, painted * vec3<f32>(1.28, 0.8, 0.42), torch) + struck;
}

// The glass in a wall's picture, which is blue where the stone is yellow: in some rooms there is light.
fn panes(i: Varying, t: vec3<f32>) -> vec3<f32> {
    if (!windowed(i)) { return vec3<f32>(0.0); }
    let glass = smoothstep(0.0, 0.07, t.b - t.r);
    let window = vec2<f32>(floor(i.uv.x) * 2.0 + step(0.46, fract(i.uv.x)), floor(i.uv.y));
    let torch = smoothstep(0.02, 0.2, i.color.r - i.color.b);
    let room = max(hash(window * 1.37 + floor(i.world.xz / 48.0) * 5.1 + 3.0), torch * 0.95);
    let flicker = 0.93 + 0.07 * noise(vec2<f32>(g.eye.w * 1.7, room * 91.0));
    return vec3<f32>(1.0, 0.6, 0.2) * glass * smoothstep(0.47, 0.53, room) * (0.45 + 0.9 * room) * flicker * (0.45 + 0.9 * dot(t, vec3<f32>(0.33)));
}

@fragment
fn solid(i: Varying) -> @location(0) vec4<f32> {
    let t = textureSample(tex, smp, i.uv);
    if (t.a < 0.4) { discard; }
    // For title_rush.wgsl: how far ahead the car is, and 1 for all else
    let far = max(dot(i.world - g.eye.xyz, g.forward.xyz), 0.0);
    let ahead = select(1.0, far / (far + 8.0), m.kind.x > 0.5);
    let transmit = mist_transmit(i.world, i.clip.xy);
    return vec4<f32>(graded(misted_with(lit(i, t.rgb), i.world, transmit))
        + panes(i, t.rgb) * (transmit.x * transmit.y), ahead);
}

@fragment
fn blend(i: Varying) -> @location(0) vec4<f32> {
    let t = textureSample(tex, smp, i.uv);
    let a = t.a * i.color.a;
    if (a < 0.04) { discard; }
    return vec4<f32>(graded(misted(lit(i, t.rgb), i.world, false, i.clip.xy)), a);
}

// Light added to the picture: the windows, the moon, the car's lamps.
@fragment
fn glow(i: Varying) -> @location(0) vec4<f32> {
    let t = textureSample(tex, smp, i.uv);
    let flicker = 0.92 + 0.08 * noise(vec2<f32>(g.eye.w * 1.7, dot(i.world, vec3<f32>(3.1, 1.3, 2.7))));
    // The lamps' beams die out ahead of the car instead of stopping
    let reach = select(1.0, 1.0 - smoothstep(2.0, 9.0, distance(i.world, g.car.xyz)), m.kind.x > 0.5);
    // Not every candle burns alike
    let room = select(0.55 + 0.75 * hash(floor(i.world.xz * 0.35) + floor(i.world.y * 0.3)), 1.0, m.kind.x > 0.5);
    return vec4<f32>(misted(t.rgb * room * reach * i.color.rgb * select(5.2, 0.8, m.kind.x > 0.5) * m.kind.y * flicker, i.world, true, i.clip.xy), 0.0);
}

struct SkyVarying { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };

@vertex
fn sky_vs(@builtin(vertex_index) n: u32) -> SkyVarying {
    let at = vec2<f32>(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return SkyVarying(vec4<f32>(at, 1.0, 1.0), at);
}

// Straight pieces from one chance point to the next, as lightning goes.
fn piece(y: f32, seed: f32) -> f32 {
    return mix(hash(vec2<f32>(floor(y), seed)), hash(vec2<f32>(floor(y) + 1.0, seed)), fract(y)) - 0.5;
}
fn jag(y: f32, seed: f32) -> f32 {
    return piece(y * 15.0, seed) * 0.11 + piece(y * 52.0, seed + 5.0) * 0.03 + piece(y * 170.0, seed + 8.0) * 0.007;
}

// A stroke zigzagging down to the hills with two branches; `at` is across and up from where it lands.
fn bolt(at: vec2<f32>, seed: f32) -> f32 {
    let main = abs(at.x - jag(at.y, seed));
    var line = 0.0011 / (main + 0.0006) * step(0.0, at.y);
    for (var k = 1; k < 3; k++) {
        let start = 0.14 + 0.17 * hash(vec2<f32>(seed, f32(k)));
        let down = start - at.y;
        let lean = select(-0.8, 0.8, k == 1);
        let off = abs(at.x - jag(start, seed) - down * lean - 0.4 * (jag(at.y * 1.4, seed + f32(k) * 9.0) - jag(start * 1.4, seed + f32(k) * 9.0)));
        line += 0.0005 / (off + 0.0006) * step(0.0, down) * smoothstep(0.11, 0.0, down);
    }
    return min(line, 2.2);
}

@fragment
fn sky(i: SkyVarying) -> @location(0) vec4<f32> {
    let dir = normalize(g.forward.xyz + g.right.xyz * i.at.x + g.up.xyz * i.at.y);
    let t = g.eye.w;
    let flash = g.right.w;
    var c = night(dir);
    // Ragged storm clouds in two layers, the lower driven faster
    let over = dir.xz / (max(dir.y, 0.0) + 0.2);
    let bank = clouds(over * 1.15 + vec2<f32>(t * 0.035, t * 0.014));
    let warp = vec2<f32>(bank, clouds(over * 1.7 + 9.0)) * 1.3;
    let torn = clouds(over * vec2<f32>(2.0, 2.6) + warp - vec2<f32>(t * 0.075, t * 0.01));
    let body = smoothstep(0.3, 0.8, bank * 0.6 + torn * 0.5);
    let rim = smoothstep(0.42, 0.62, torn) * (1.0 - smoothstep(0.62, 0.86, torn));
    let near_moon = pow(max(dot(dir, g.moon.xyz), 0.0), 9.0);
    let dark = vec3<f32>(0.013, 0.018, 0.046);
    let pale = vec3<f32>(0.125, 0.15, 0.255) + vec3<f32>(0.1, 0.12, 0.17) * near_moon;
    c = mix(c, mix(dark, pale, pow(torn, 2.4) * 2.7), body * 0.95) + pale * rim * 0.4;
    c *= 0.72 + 0.28 * smoothstep(0.75, 0.05, dir.y);
    // A few stars where it has torn open
    let star = hash(floor(dir.xz / (dir.y + 0.35) * 190.0) + 7.0);
    c += vec3<f32>(0.3, 0.36, 0.48) * smoothstep(0.9982, 1.0, star) * (1.0 - body) * smoothstep(0.08, 0.3, dir.y);
    if (flash > 0.002) {
        let way = stroke_way();
        let across = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), way));
        let at = vec2<f32>(dot(dir, across), dir.y - 0.0);
        let lights = pow(max(dot(dir, way), 0.0), 14.0);
        c += vec3<f32>(0.3, 0.35, 0.52) * flash * lights * (0.25 + 1.5 * torn * body);
        // Some only light the clouds up from within
        let seen = step(0.45, hash(vec2<f32>(g.up.w, 1.3)));
        c += vec3<f32>(0.8, 0.86, 1.0) * bolt(at, g.up.w * 7.13) * smoothstep(0.25, 0.75, flash) * seen * smoothstep(0.42, 0.3, dir.y);
    }
    // The bank of mist goes on to the horizon
    let far = select(900.0, min(900.0, (g.eye.y - 20.0) / max(-dir.y, 0.001)), dir.y < 0.0);
    return vec4<f32>(graded(misted(c, g.eye.xyz + dir * far, false, i.clip.xy)), 1.0);
}
