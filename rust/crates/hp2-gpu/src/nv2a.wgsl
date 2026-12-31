struct DrawCB {
    vp: vec4<f32>,         // guest w, h, 1/zmax, debug_mode
    ctl: vec4<u32>,        // combiner control, stage program, final0, final1
    cw: array<vec4<u32>, 8>,
    fac0: array<vec4<f32>, 8>,
    fac1: array<vec4<f32>, 8>,
    fin_c0: vec4<f32>,
    fin_c1: vec4<f32>,
    fogc: vec4<f32>,
    misc: vec4<u32>,       // rc_seen, alpha_test_func (0 off), alpha_ref, clip_plane_mode
    tsz: array<vec4<f32>, 4>, // xy coord scale, z usable, w force_alpha_one
    opts: vec4<f32>,       // x half_px offset, z natural textures' strength
    look: array<vec4<f32>, 4>, // mean colour; w 1: grainy, 0: built of rows and columns
    bump: array<vec4<f32>, 4>, // how far a stage bends its texture: 00, 01, 11, 10
}

@group(0) @binding(0) var<uniform> cb: DrawCB;
@group(0) @binding(1) var T0: texture_2d<f32>;
@group(0) @binding(2) var T1: texture_2d<f32>;
@group(0) @binding(3) var T2: texture_2d<f32>;
@group(0) @binding(4) var T3: texture_2d<f32>;
@group(0) @binding(5) var S0: sampler;
@group(0) @binding(6) var S1: sampler;
@group(0) @binding(7) var S2: sampler;
@group(0) @binding(8) var S3: sampler;

struct VSI {
    @location(0) p: vec4<f32>,
    @location(1) d0: vec4<f32>,
    @location(2) d1: vec4<f32>,
    @location(3) t0: vec4<f32>,
    @location(4) t1: vec4<f32>,
    @location(5) t2: vec4<f32>,
    @location(6) t3: vec4<f32>,
    @location(7) fog: f32,
}

struct PSI {
    @builtin(position) p: vec4<f32>,
    @location(0) d0: vec4<f32>,
    @location(1) d1: vec4<f32>,
    @location(2) t0: vec4<f32>,
    @location(3) t1: vec4<f32>,
    @location(4) t2: vec4<f32>,
    @location(5) t3: vec4<f32>,
    @location(6) fog: f32,
    @location(7) corner: vec3<f32>,
}

@vertex
fn vs_main(i: VSI, @builtin(vertex_index) n: u32) -> PSI {
    var o: PSI;
    let w = select(1.0, i.p.w, i.p.w != 0.0);
    var at = i.p.xy + cb.opts.x;
    // 2D up to the picture's far sides covers them: half a pixel of the console's is several of ours
    at = select(at, cb.vp.xy, vec2<bool>(abs(w - 1.0) < 1e-4) & (abs(at - cb.vp.xy) < vec2<f32>(1.01)));
    let x = at.x / cb.vp.x * 2.0 - 1.0;
    let y = 1.0 - at.y / cb.vp.y * 2.0;
    let z = i.p.z * cb.vp.z;
    // A scene's depth is 1/w for every point of it, the ones cut near the camera too. The game's own z is that times its
    // near plane, but it lies so close to 1 that a 32-bit number loses centimetres: leaves and panes flickered
    let scene = abs(w - 1.0) > 1e-4;
    let opz = select(z * w, select((1.0 - z) * w, 1.0, scene), cb.opts.y > 0.5);
    o.p = vec4<f32>(x * w, y * w, opz, w);
    o.d0 = clamp(i.d0, vec4<f32>(0.0), vec4<f32>(1.0));
    o.d1 = clamp(i.d1, vec4<f32>(0.0), vec4<f32>(1.0));
    o.t0 = i.t0;
    o.t1 = i.t1;
    o.t2 = i.t2;
    o.t3 = i.t3;
    o.fog = i.fog;
    o.corner = vec3<f32>(vec3<u32>(n % 3u) == vec3<u32>(0u, 1u, 2u));
    return o;
}

fn map_in(x: f32, b: u32) -> f32 {
    let p = max(x, 0.0);
    switch ((b >> 5u) & 7u) {
        case 0u: { return p; }
        case 1u: { return 1.0 - clamp(x, 0.0, 1.0); }
        case 2u: { return 2.0 * p - 1.0; }
        case 3u: { return -2.0 * p + 1.0; }
        case 4u: { return p - 0.5; }
        case 5u: { return -p + 0.5; }
        case 6u: { return x; }
        default: { return -x; }
    }
}

fn map_out(x: f32, m: u32) -> f32 {
    if (m == 0x08u) { return x - 0.5; }
    if (m == 0x10u) { return x * 2.0; }
    if (m == 0x18u) { return (x - 0.5) * 2.0; }
    if (m == 0x20u) { return x * 4.0; }
    if (m == 0x30u) { return x * 0.5; }
    return x;
}

fn get_reg(R: ptr<function, array<vec4<f32>, 16>>, idx: u32) -> vec4<f32> {
    return (*R)[idx & 15u];
}

fn rgb_in(R: ptr<function, array<vec4<f32>, 16>>, b: u32) -> vec3<f32> {
    let r = get_reg(R, b);
    let v = select(r.rgb, r.aaa, (b & 0x10u) != 0u);
    return vec3<f32>(map_in(v.x, b), map_in(v.y, b), map_in(v.z, b));
}

fn a_in(R: ptr<function, array<vec4<f32>, 16>>, b: u32) -> f32 {
    let r = get_reg(R, b);
    return map_in(select(r.b, r.a, (b & 0x10u) != 0u), b);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(
        dot(p, vec2<f32>(127.1, 311.7)),
        dot(p, vec2<f32>(269.5, 183.3)),
    );
    return fract(sin(q) * 43758.5453123);
}

fn soft_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash22(i).x, hash22(i + vec2<f32>(1.0, 0.0)).x, u.x);
    let b = mix(hash22(i + vec2<f32>(0.0, 1.0)).x, hash22(i + vec2<f32>(1.0, 1.0)).x, u.x);
    return mix(a, b, u.y);
}

// A texture laid out over and over, made not to look it. Grainy ones (grass, earth) are put together anew from three
// chance places at each point (Heitz & Neyret), keeping their contrast; those with lines of their own keep their
// pattern. Both get wide, soft patches of lighter and darker, which the eye follows instead of the repeat.
fn sample_stochastic(uv: vec2<f32>, tex: texture_2d<f32>, samp: sampler, look: vec4<f32>, strength: f32) -> vec4<f32> {
    let dux = dpdx(uv);
    let duy = dpdy(uv);
    let base = textureSampleGrad(tex, samp, uv, dux, duy);
    // Cut-out foliage, lattices, signs and decals stay as they are.
    if (base.a < 0.95 || (cb.misc.y != 0u && cb.misc.z > 4u)) {
        return base;
    }
    var c = base.rgb;
    if (look.w > 0.5) {
        let p = uv * 1.7;
        let s = vec2<f32>(p.x + p.y * 0.57735027, p.y * 1.15470054);
        let i = floor(s);
        let f = fract(s);
        let upper = (f.x + f.y) > 1.0;
        let v0 = select(i, i + vec2<f32>(1.0, 1.0), upper);
        let v1 = i + vec2<f32>(1.0, 0.0);
        let v2 = i + vec2<f32>(0.0, 1.0);
        let b = select(vec3<f32>(1.0 - f.x - f.y, f.x, f.y), vec3<f32>(f.x + f.y - 1.0, 1.0 - f.y, 1.0 - f.x), upper);
        let c0 = textureSampleGrad(tex, samp, uv + hash22(v0), dux, duy);
        let c1 = textureSampleGrad(tex, samp, uv + hash22(v1), dux, duy);
        let c2 = textureSampleGrad(tex, samp, uv + hash22(v2), dux, duy);
        if (min(min(c0.a, c1.a), c2.a) > 0.95) {
            let w = b * b * b / dot(b * b * b, vec3<f32>(1.0));
            let mixed = (c0.rgb - look.rgb) * w.x + (c1.rgb - look.rgb) * w.y + (c2.rgb - look.rgb) * w.z;
            c = mix(c, clamp(look.rgb + mixed / length(w), vec3<f32>(0.0), vec3<f32>(1.0)), min(strength * 1.5, 1.0));
        }
    }
    let patches = soft_noise(uv * 0.31) * 0.65 + soft_noise(uv * 0.83 + 17.0) * 0.35 - 0.5;
    return vec4<f32>(c * (1.0 + patches * 0.75 * strength), base.a);
}

// How far inside its surface a place of a triangle is, 0 on the rim. `bits`: what is inside, its corners and the middles of
// its sides; between those it goes evenly, the same from both sides of an edge.
fn inside(at: vec3<f32>, bits: f32) -> f32 {
    let b = u32(round(bits));
    let corners = vec3<f32>((vec3<u32>(b) >> vec3<u32>(0u, 1u, 2u)) & vec3<u32>(1u));
    let middles = vec3<f32>((vec3<u32>(b) >> vec3<u32>(3u, 4u, 5u)) & vec3<u32>(1u));
    if (at.x > 0.5) { return dot(vec3<f32>(at.x * 2.0 - 1.0, at.y * 2.0, at.z * 2.0), vec3<f32>(corners.x, middles.x, middles.z)); }
    if (at.y > 0.5) { return dot(vec3<f32>(at.y * 2.0 - 1.0, at.x * 2.0, at.z * 2.0), vec3<f32>(corners.y, middles.x, middles.y)); }
    if (at.z > 0.5) { return dot(vec3<f32>(at.z * 2.0 - 1.0, at.x * 2.0, at.y * 2.0), vec3<f32>(corners.z, middles.z, middles.y)); }
    return dot(vec3<f32>(1.0) - 2.0 * at.zxy, middles);
}

// A texture's 0..1 as the signed byte it stands for, -1..1
fn as_signed(x: vec2<f32>) -> vec2<f32> {
    let b = x * 255.0;
    return select(b, b - 256.0, b >= vec2<f32>(128.0)) / 127.0;
}

fn sample_stage(st: u32, tc: vec4<f32>, tex: texture_2d<f32>, samp: sampler, use_stoch: bool, corner: vec3<f32>, before: vec4<f32>) -> vec4<f32> {
    let mode = (cb.ctl.y >> (st * 5u)) & 31u;
    if (mode == 0u) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    if (mode == 1u || mode == 2u) {
        let q = select(1.0, tc.w, tc.w != 0.0);
        if (cb.tsz[st].z > 0.0) {
            let uv = tc.xy / q * cb.tsz[st].xy;
            let stoch_ok = use_stoch && ((cb.misc.w >> (16u + st)) & 1u) != 0u && cb.opts.z > 0.001;
            let c = select(
                textureSample(tex, samp, uv),
                sample_stochastic(uv, tex, samp, cb.look[st], cb.opts.z * smoothstep(0.0, 0.5, inside(corner, tc.z))),
                stoch_ok,
            );
            return vec4<f32>(c.rgb, select(c.a, 1.0, cb.tsz[st].w > 0.5));
        }
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }
    if (mode == 3u) {
        if (cb.tsz[st].z > 0.0) {
            let uv = tc.xy * cb.tsz[st].xy;
            let c = textureSample(tex, samp, uv);
            return vec4<f32>(c.rgb, select(c.a, 1.0, cb.tsz[st].w > 0.5));
        }
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }
    if (mode == 6u && cb.tsz[st].z > 0.0) { // bent by the stage before: the scene through the washing machine's glass
        let d = as_signed(before.bg);
        let m = cb.bump[st];
        let c = textureSample(tex, samp, (tc.xy + vec2<f32>(m.x * d.x + m.w * d.y, m.y * d.x + m.z * d.y)) * cb.tsz[st].xy);
        return vec4<f32>(c.rgb, select(c.a, 1.0, cb.tsz[st].w > 0.5));
    }
    if (mode == 4u) { return clamp(tc, vec4<f32>(0.0), vec4<f32>(1.0)); }
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

@fragment
fn fs_main(i: PSI) -> @location(0) vec4<f32> {
    let use_stoch = i.p.w < 0.65; // perspective 3D geometry only (1/w < 0.65 => w > 1.54)
    var t: array<vec4<f32>, 4>;
    t[0] = sample_stage(0u, i.t0, T0, S0, use_stoch, i.corner, vec4<f32>(0.0));
    t[1] = sample_stage(1u, i.t1, T1, S1, use_stoch, i.corner, t[0]);
    t[2] = sample_stage(2u, i.t2, T2, S2, use_stoch, i.corner, t[1]);
    t[3] = sample_stage(3u, i.t3, T3, S3, use_stoch, i.corner, t[2]);

    // Clip-plane discard (mode 5)
    for (var st: u32 = 0u; st < 4u; st = st + 1u) {
        let mode = (cb.ctl.y >> (st * 5u)) & 31u;
        if (mode == 5u) {
            var tc = i.t0;
            if (st == 1u) { tc = i.t1; }
            else if (st == 2u) { tc = i.t2; }
            else if (st == 3u) { tc = i.t3; }
            for (var j: u32 = 0u; j < 4u; j = j + 1u) {
                let ge = ((cb.misc.w >> (st * 4u + j)) & 1u) != 0u;
                if (select(tc[j] < 0.0, tc[j] >= 0.0, ge)) { discard; }
            }
        }
    }

    var o: vec4<f32>;
    if (cb.misc.x == 0u) {
        o = select(i.d0, t[0] * i.d0, (cb.ctl.y & 31u) != 0u);
    } else {
        var R: array<vec4<f32>, 16>;
        for (var k: u32 = 0u; k < 16u; k = k + 1u) {
            R[k] = vec4<f32>(0.0);
        }
        R[3] = vec4<f32>(cb.fogc.rgb, clamp(i.fog, 0.0, 1.0));
        R[4] = i.d0;
        R[5] = i.d1;
        R[8] = t[0];
        R[9] = t[1];
        R[10] = t[2];
        R[11] = t[3];
        R[12].a = select(1.0, t[0].a, (cb.ctl.y & 31u) != 0u);

        let n = min(cb.ctl.x & 0xFFu, 8u);
        let fl = cb.ctl.x >> 8u;
        for (var s: u32 = 0u; s < n; s = s + 1u) {
            let icw = cb.cw[s].x;
            let aicw = cb.cw[s].y;
            let ocw = cb.cw[s].z;
            let aocw = cb.cw[s].w;
            let f = ocw >> 12u;
            let af = aocw >> 12u;
            R[1] = cb.fac0[select(0u, s, (fl & 0x010u) != 0u)];
            R[2] = cb.fac1[select(0u, s, (fl & 0x100u) != 0u)];
            let mux = select((u32(R[12].a * 255.0) & 1u) != 0u, R[12].a >= 0.5, (fl & 1u) != 0u);

            let A = rgb_in(&R, icw >> 24u);
            let B = rgb_in(&R, icw >> 16u);
            let C = rgb_in(&R, icw >> 8u);
            let D = rgb_in(&R, icw);
            let aA = a_in(&R, aicw >> 24u);
            let aB = a_in(&R, aicw >> 16u);
            let aC = a_in(&R, aicw >> 8u);
            let aD = a_in(&R, aicw);

            let pab = select(A * B, vec3<f32>(dot(A, B)), (f & 2u) != 0u);
            let pcd = select(C * D, vec3<f32>(dot(C, D)), (f & 1u) != 0u);
            let sum = select(pab + pcd, select(pab, pcd, mux), (f & 4u) != 0u);
            let m = f & 0x38u;
            let ab = clamp(vec3<f32>(map_out(pab.x, m), map_out(pab.y, m), map_out(pab.z, m)), vec3<f32>(-1.0), vec3<f32>(1.0));
            let cd = clamp(vec3<f32>(map_out(pcd.x, m), map_out(pcd.y, m), map_out(pcd.z, m)), vec3<f32>(-1.0), vec3<f32>(1.0));
            let ms = clamp(vec3<f32>(map_out(sum.x, m), map_out(sum.y, m), map_out(sum.z, m)), vec3<f32>(-1.0), vec3<f32>(1.0));

            let apab = aA * aB;
            let apcd = aC * aD;
            let asum = select(apab + apcd, select(apab, apcd, mux), (af & 4u) != 0u);
            let am = af & 0x38u;
            let aab = clamp(map_out(apab, am), -1.0, 1.0);
            let acd = clamp(map_out(apcd, am), -1.0, 1.0);
            let ams = clamp(map_out(asum, am), -1.0, 1.0);

            var d = (ocw >> 4u) & 15u;
            if (d != 0u) {
                R[d] = vec4<f32>(ab, select(R[d].a, ab.z, (f & 0x80u) != 0u));
            }
            d = ocw & 15u;
            if (d != 0u) {
                R[d] = vec4<f32>(cd, select(R[d].a, cd.z, (f & 0x40u) != 0u));
            }
            d = (ocw >> 8u) & 15u;
            if (d != 0u) {
                R[d] = vec4<f32>(ms, R[d].a);
            }
            d = (aocw >> 4u) & 15u;
            if (d != 0u) { R[d].a = aab; }
            d = aocw & 15u;
            if (d != 0u) { R[d].a = acd; }
            d = (aocw >> 8u) & 15u;
            if (d != 0u) { R[d].a = ams; }
            R[0] = vec4<f32>(0.0);
        }

        if (cb.ctl.z != 0u || cb.ctl.w != 0u) {
            let f0 = cb.ctl.z;
            let f1 = cb.ctl.w;
            let ff = f1 & 0xFFu;
            R[1] = cb.fin_c0;
            R[2] = cb.fin_c1;
            let va = select(R[5].rgb, vec3<f32>(1.0) - R[5].rgb, (ff & 0x40u) != 0u);
            let vb = select(R[12].rgb, vec3<f32>(1.0) - R[12].rgb, (ff & 0x20u) != 0u);
            let vsum = va + vb;
            R[14] = vec4<f32>(select(vsum, clamp(vsum, vec3<f32>(0.0), vec3<f32>(1.0)), (ff & 0x80u) != 0u), 0.0);
            let E = rgb_in(&R, f1 >> 24u);
            let F = rgb_in(&R, f1 >> 16u);
            R[15] = vec4<f32>(E * F, 0.0);
            let A = rgb_in(&R, f0 >> 24u);
            let B = rgb_in(&R, f0 >> 16u);
            let C = rgb_in(&R, f0 >> 8u);
            let D = rgb_in(&R, f0);
            o = vec4<f32>(D + C * (vec3<f32>(1.0) - A) + B * A, a_in(&R, f1 >> 8u));
        } else {
            o = R[12];
        }
    }

    o = clamp(o, vec4<f32>(0.0), vec4<f32>(1.0));
    if (cb.misc.y != 0u) {
        let v = i32(o.a * 255.0 + 0.5);
        let r = i32(cb.misc.z & 0xFFu);
        var ok = true;
        switch (cb.misc.y) {
            case 0x200u: { ok = false; }
            case 0x201u: { ok = v < r; }
            case 0x202u: { ok = v == r; }
            case 0x203u: { ok = v <= r; }
            case 0x204u: { ok = v > r; }
            case 0x205u: { ok = v != r; }
            case 0x206u: { ok = v >= r; }
            default: { ok = true; }
        }
        if (!ok) { discard; }
    }
    return o;
}
