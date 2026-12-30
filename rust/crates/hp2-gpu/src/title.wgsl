struct Globals {
    view_proj: mat4x4<f32>,
    // World ray through a point of the screen: right, up (scaled by the field of view), forward.
    right: vec4<f32>,
    up: vec4<f32>,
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
@group(1) @binding(0) var<uniform> m: Model;
@group(2) @binding(0) var tex: texture_2d<f32>;
@group(2) @binding(1) var smp: sampler;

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

fn night(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, -0.2, 1.0);
    let glow = pow(max(dot(dir, g.moon.xyz), 0.0), 5.0);
    return mix(vec3<f32>(0.13, 0.235, 0.47), vec3<f32>(0.018, 0.038, 0.125), smoothstep(-0.05, 0.55, up))
        + vec3<f32>(0.09, 0.14, 0.22) * glow;
}

// The blue mist: thin everywhere, thick over the lake and low ground, drifting.
fn misted(color: vec3<f32>, world: vec3<f32>, glows: f32) -> vec3<f32> {
    let ray = world - g.eye.xyz;
    let far = length(ray);
    let dir = ray / max(far, 0.001);
    let t = g.eye.w;
    let fall = 0.055;
    let low = 0.02 * exp(-max(g.eye.y - 24.0, 0.0) * fall);
    let slope = dir.y * fall;
    let layer = low * select((1.0 - exp(-far * slope)) / slope, far, abs(slope) < 1e-4);
    let drift = pow(clouds(world.xz * 0.02 + vec2<f32>(t * 0.02, t * 0.008)) * 1.75, 2.5);
    let thick = 1.0 - exp(-(far * 0.0011 + layer * drift));
    let air = night(vec3<f32>(dir.x, max(dir.y, 0.02), dir.z)) * 1.25;
    return mix(color, air * (1.0 - glows), thick);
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

fn lit(i: Varying, base: vec3<f32>) -> vec3<f32> {
    if (m.kind.x > 0.5) {
        let n = normalize(i.normal);
        let to_eye = normalize(g.eye.xyz - i.world);
        let moon = max(dot(n, g.moon.xyz), 0.0);
        let sky = 0.5 + 0.5 * n.y;
        let shine = pow(max(dot(reflect(-g.moon.xyz, n), to_eye), 0.0), 24.0);
        let edge = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0);
        return base * (vec3<f32>(0.26, 0.33, 0.48) * (0.55 + 0.75 * sky) + vec3<f32>(0.62, 0.74, 0.95) * moon)
            + vec3<f32>(0.55, 0.68, 0.95) * (shine * 0.45 + edge * 0.16);
    }
    // The painted light runs in long streaks; held back at its brightest it reads as stone, not as metal
    let light = i.color.rgb * 2.0;
    let painted = base * light / (0.55 + 0.6 * light);
    let grey = dot(painted, vec3<f32>(0.3, 0.55, 0.15));
    let blue = mix(vec3<f32>(grey), painted, 0.4) * vec3<f32>(1.35, 1.8, 2.7);
    // Where a torch was painted, its own colour
    let torch = smoothstep(0.02, 0.2, i.color.r - i.color.b);
    return mix(blue, painted * vec3<f32>(1.9, 1.45, 1.0), torch);
}

@fragment
fn solid(i: Varying) -> @location(0) vec4<f32> {
    let t = textureSample(tex, smp, i.uv);
    if (t.a < 0.4) { discard; }
    return vec4<f32>(misted(lit(i, t.rgb), i.world, 0.0), 1.0);
}

@fragment
fn blend(i: Varying) -> @location(0) vec4<f32> {
    let t = textureSample(tex, smp, i.uv);
    let a = t.a * i.color.a;
    if (a < 0.04) { discard; }
    return vec4<f32>(misted(lit(i, t.rgb), i.world, 0.0), a);
}

// Light added to the picture: the windows, the moon, the car's lamps.
@fragment
fn glow(i: Varying) -> @location(0) vec4<f32> {
    let t = textureSample(tex, smp, i.uv);
    let flicker = 0.92 + 0.08 * noise(vec2<f32>(g.eye.w * 1.7, dot(i.world, vec3<f32>(3.1, 1.3, 2.7))));
    // The lamps' beams die out ahead of the car instead of stopping
    let reach = select(1.0, 1.0 - smoothstep(3.0, 13.0, distance(i.world, g.car.xyz)), m.kind.x > 0.5);
    return vec4<f32>(misted(t.rgb * reach * i.color.rgb * select(3.4, 1.3, m.kind.x > 0.5) * m.kind.y * flicker, i.world, 1.0), 0.0);
}

struct SkyVarying { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };

@vertex
fn sky_vs(@builtin(vertex_index) n: u32) -> SkyVarying {
    let at = vec2<f32>(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return SkyVarying(vec4<f32>(at, 1.0, 1.0), at);
}

@fragment
fn sky(i: SkyVarying) -> @location(0) vec4<f32> {
    let dir = normalize(g.forward.xyz + g.right.xyz * i.at.x + g.up.xyz * i.at.y);
    let t = g.eye.w;
    var c = night(dir);
    let over = dir.xz / (max(dir.y, 0.0) + 0.16);
    let bank = clouds(over * 0.85 + vec2<f32>(t * 0.006, t * 0.0025));
    let wisp = clouds(over * 2.3 - vec2<f32>(t * 0.011, 0.0) + bank);
    let cover = smoothstep(0.32, 0.78, bank * 0.75 + wisp * 0.32);
    let near_moon = pow(max(dot(dir, g.moon.xyz), 0.0), 14.0);
    let star = hash(floor(dir.xz / (dir.y + 0.35) * 190.0) + 7.0);
    let twinkle = 0.6 + 0.4 * sin(t * 1.3 + star * 900.0);
    c += vec3<f32>(0.6, 0.72, 0.95) * smoothstep(0.9972, 1.0, star) * twinkle * (1.0 - cover) * smoothstep(0.03, 0.25, dir.y);
    let lining = vec3<f32>(0.15, 0.25, 0.48) * (0.45 + 0.75 * wisp) + vec3<f32>(0.26, 0.34, 0.5) * near_moon;
    c = mix(c, lining, cover * 0.85);
    // The moon's own light through the clouds
    let disc = dot(dir, g.moon.xyz);
    c += vec3<f32>(0.85, 0.9, 1.0) * (smoothstep(0.99915, 0.99935, disc) * (1.0 - 0.6 * cover) + 0.22 * pow(max(disc, 0.0), 260.0));
    return vec4<f32>(c, 1.0);
}
