// What gives the title's flight its speed: whatever moves is smeared along its way, as a film's shutter does, and while
// the car all but hits the camera the rest streams away from where it is heading.
struct Rush {
    car: vec4<f32>,    // the car's way while the shutter is open, in the view's right, up and forward; w: how far ahead it is
    view: vec4<f32>,   // xy: how far the view turned meanwhile; zw: where on the screen the car is heading
    much: vec4<f32>,   // x: how much of the rush there is, 0 to 1; y: seconds; z: the picture's width over its height
};
@group(0) @binding(0) var<uniform> r: Rush;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var bloom_tex: texture_2d<f32>;

const STEPS: i32 = 20;

struct Varying { @builtin(position) clip: vec4<f32>, @location(0) at: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) n: u32) -> Varying {
    let at = vec2<f32>(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return Varying(vec4<f32>(at, 0.0, 1.0), at);
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// Light adds up as light, not as the numbers it is kept in.
fn seen(at: vec2<f32>) -> vec4<f32> {
    let c = textureSampleLevel(picture, smp, clamp(at * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0);
    return vec4<f32>(c.rgb * c.rgb, c.a);
}

// `solid` in title.wgsl keeps in the alpha how far ahead the car is, and 1 where it is not.
fn is_car(a: f32) -> bool { return a < 0.97; }

fn way(at: vec2<f32>, ahead: f32) -> vec2<f32> {
    return (r.car.xy - at * r.car.z) / max(ahead, 0.9) + r.view.xy;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), s.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), s.x), s.y);
}

// Rags of mist torn past, drawn out from where the car is heading.
fn wisps(at: vec2<f32>) -> f32 {
    let off = (at - r.view.zw) * vec2<f32>(r.much.z, 1.0);
    let far = length(off);
    // Round the circle without a seam: by the direction itself, not its angle
    let way = off / max(far, 0.01);
    let depth = log(max(far, 0.01));
    let fine = noise(way * 13.0 + vec2<f32>(0.0, 40.0)) * noise(way * 31.0 + 9.0);
    let rag = noise(vec2<f32>(way.x * 5.0 + way.y * 3.0, depth * 2.2 - r.much.y * 6.5));
    return smoothstep(0.22, 0.75, fine) * smoothstep(0.35, 0.9, rag) * smoothstep(0.7, 2.2, far);
}

@fragment
fn fs(i: Varying) -> @location(0) vec4<f32> {
    let here = seen(i.at);
    let jitter = hash(i.clip.xy + fract(r.much.y) * 61.0) - 0.5;

    // Beside the car its smear reaches here from the nearest part of it on the way
    var nearest = here.a;
    if (!is_car(nearest) && r.car.w > 0.0) {
        let guess = way(i.at, r.car.w);
        if (dot(guess, guess) > 1e-6) {
            for (var k = 0; k < STEPS; k++) {
                nearest = min(nearest, seen(i.at + guess * ((f32(k) + 0.5 + jitter) / f32(STEPS) - 0.5)).a);
            }
        }
    }

    var behind = vec4<f32>(0.0);
    let streaming = r.view.xy + (i.at - r.view.zw) * 0.09 * r.much.x;
    if (dot(streaming, streaming) > 1e-6) {
        for (var k = 0; k < STEPS; k++) {
            let s = seen(i.at - streaming * ((f32(k) + 0.5 + jitter) / f32(STEPS) - 0.5));
            behind += vec4<f32>(s.rgb, 1.0) * select(1.0, 0.0, is_car(s.a));
        }
    } else if (!is_car(here.a)) {
        behind = vec4<f32>(here.rgb, 1.0);
    }

    var car = vec4<f32>(0.0);
    if (is_car(nearest)) {
        let along = way(i.at, 8.0 * nearest / (1.0 - nearest));
        if (dot(along, along) > 1e-6) {
            for (var k = 0; k < STEPS; k++) {
                let s = seen(i.at - along * ((f32(k) + 0.5 + jitter) / f32(STEPS) - 0.5));
                if (is_car(s.a)) {
                    car += vec4<f32>(s.rgb, 1.0);
                } else if (is_car(here.a)) {
                    // What the car lets through at its edge
                    behind += vec4<f32>(s.rgb, 1.0);
                }
            }
        } else if (is_car(here.a)) {
            car = vec4<f32>(here.rgb, 1.0);
        }
    }
    let covered = select(car.a / f32(STEPS), 1.0, behind.a == 0.0);
    var c = mix(behind.rgb / max(behind.a, 1.0), car.rgb / max(car.a, 1.0), covered);
    if (r.much.x > 0.01) {
        c += vec3<f32>(0.02, 0.027, 0.044) * wisps(i.at) * r.much.x * (1.0 - covered);
    }
    let uv = clamp(i.at * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    c += textureSampleLevel(bloom_tex, smp, uv, 0.0).rgb * 0.62;
    // Filmic shoulder keeps glowing windows and lightning luminous without clipping to flat white.
    c = (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14);
    c = clamp(c * 1.18, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(sqrt(c), 1.0);
}

fn bloom_sample(uv: vec2<f32>) -> vec3<f32> {
    // 2x2 box tap prevents tiny distant windows from aliasing into blocky squares in quarter-res bloom.
    let px = 0.5 / vec2<f32>(textureDimensions(picture));
    let raw = (textureSampleLevel(picture, smp, clamp(uv + vec2<f32>(-px.x, -px.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb
             + textureSampleLevel(picture, smp, clamp(uv + vec2<f32>( px.x, -px.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb
             + textureSampleLevel(picture, smp, clamp(uv + vec2<f32>(-px.x,  px.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb
             + textureSampleLevel(picture, smp, clamp(uv + vec2<f32>( px.x,  px.y), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb) * 0.25;
    let lin = raw * raw;
    let peak = max(lin.r, max(lin.g, lin.b));
    return lin * smoothstep(0.40, 0.85, peak);
}

@fragment
fn bloom_h(i: Varying) -> @location(0) vec4<f32> {
    let uv = i.at * vec2<f32>(0.5, -0.5) + 0.5;
    let step = 4.0 / vec2<f32>(textureDimensions(picture)) * 1.1;
    var sum = bloom_sample(uv) * 0.227;
    sum += (bloom_sample(uv + vec2<f32>(step.x * 1.0, 0.0)) + bloom_sample(uv - vec2<f32>(step.x * 1.0, 0.0))) * 0.194;
    sum += (bloom_sample(uv + vec2<f32>(step.x * 2.0, 0.0)) + bloom_sample(uv - vec2<f32>(step.x * 2.0, 0.0))) * 0.121;
    sum += (bloom_sample(uv + vec2<f32>(step.x * 3.0, 0.0)) + bloom_sample(uv - vec2<f32>(step.x * 3.0, 0.0))) * 0.054;
    sum += (bloom_sample(uv + vec2<f32>(step.x * 4.0, 0.0)) + bloom_sample(uv - vec2<f32>(step.x * 4.0, 0.0))) * 0.016;
    return vec4<f32>(sum, 1.0);
}

fn bloom_v_at(uv: vec2<f32>, oy: f32) -> vec3<f32> {
    return textureSampleLevel(picture, smp, clamp(uv + vec2<f32>(0.0, oy), vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
}

@fragment
fn bloom_v(i: Varying) -> @location(0) vec4<f32> {
    let uv = i.at * vec2<f32>(0.5, -0.5) + 0.5;
    let step = 1.0 / vec2<f32>(textureDimensions(picture)) * 1.1;
    var sum = bloom_v_at(uv, 0.0) * 0.227;
    sum += (bloom_v_at(uv, step.y * 1.0) + bloom_v_at(uv, -step.y * 1.0)) * 0.194;
    sum += (bloom_v_at(uv, step.y * 2.0) + bloom_v_at(uv, -step.y * 2.0)) * 0.121;
    sum += (bloom_v_at(uv, step.y * 3.0) + bloom_v_at(uv, -step.y * 3.0)) * 0.054;
    sum += (bloom_v_at(uv, step.y * 4.0) + bloom_v_at(uv, -step.y * 4.0)) * 0.016;
    return vec4<f32>(sum, 1.0);
}
