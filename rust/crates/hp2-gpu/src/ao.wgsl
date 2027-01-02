// Screen-space ambient occlusion passes: SSAO, HBAO, and HBAO+.
// HBAO / bilateral blur / depth-aware bilateral upsample adapted from the LCS port (hbao.hlsl).
// Pass 1: fs_ao       -> writes (ao, normalized_dist) to Rg16Float target
// Pass 2: fs_ao_blur  -> 7-tap separable edge-aware bilateral Gaussian blur (H then V)
// Pass 3: fs_ao_apply -> 2x2 depth-aware bilateral upsample multiplied onto scene color

struct AoUniforms {
    target_size: vec4<f32>, // xy = ao rt pixels, zw = full scene viewport pixels
    flags: vec4<f32>,       // x = rev_z (1 = 1/w depth, sky 0), y = mode (1=SSAO, 2=HBAO, 3=HBAO+), z = tan_half_fov, w = aspect
    params0: vec4<f32>,     // x = radius_world, y = bias, z = strength, w = power
    params1: vec4<f32>,     // x = directions, y = steps, z = fade_start, w = fade_end
    blur_rot: vec4<f32>,    // xy = blur direction uv step, z = frame rot rad, w = near_radius_world
}

@group(0) @binding(0) var<uniform> u: AoUniforms;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
@group(0) @binding(2) var ao_tex: texture_2d<f32>;
@group(0) @binding(3) var ao_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
}

@vertex
fn vs_ao(@builtin(vertex_index) vid: u32) -> VsOut {
    var o: VsOut;
    let p = vec2<f32>(f32((vid << 1u) & 2u), f32(vid & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

fn ign(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

fn is_sky_or_2d(depth: f32, rev_z: bool) -> bool {
    if (rev_z) {
        // nv2a.wgsl writes 1/w for 3D geometry (HP2 w is ~15k/m -> depth ~1e-7..1e-3) and (1 - z) with w=1 for 2D.
        return depth <= 1e-9 || depth >= 0.01;
    }
    return depth >= 0.9999 || depth <= 0.001;
}

fn load_depth_uv(uv: vec2<f32>) -> f32 {
    let max_px = max(u.target_size.zw - vec2<f32>(1.0), vec2<f32>(0.0));
    let px = vec2<i32>(clamp(uv * u.target_size.zw, vec2<f32>(0.0), max_px));
    return textureLoad(scene_depth, px, 0);
}

fn linear_z(depth: f32, rev_z: bool) -> f32 {
    if (rev_z) {
        // Normalize HP2's guest clip w into approximate metres (~15,000 guest units per metre).
        return (1.0 / 15000.0) / max(depth, 1e-9);
    }
    // Fallback Depth24PlusStencil8 uses standard [0, 1] depth.
    return 0.5 / max(1.0 - depth, 1e-5);
}

fn reconstruct_view(uv: vec2<f32>, depth: f32, rev_z: bool) -> vec3<f32> {
    let z = linear_z(depth, rev_z);
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let thf = u.flags.z;
    return vec3<f32>(ndc.x * u.flags.w * thf * z, ndc.y * thf * z, z);
}

fn reconstruct_normal(uv: vec2<f32>, p_c: vec3<f32>, rev_z: bool) -> vec3<f32> {
    // 3-texel span eliminates float32 depth quantization tilt on flat walls/floors (from LCS hbao.hlsl).
    let texel = 3.0 / max(u.target_size.zw, vec2<f32>(1.0));
    let uv_r = clamp(uv + vec2<f32>(texel.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
    let uv_l = clamp(uv - vec2<f32>(texel.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0));
    let uv_d = clamp(uv + vec2<f32>(0.0, texel.y), vec2<f32>(0.0), vec2<f32>(1.0));
    let uv_u = clamp(uv - vec2<f32>(0.0, texel.y), vec2<f32>(0.0), vec2<f32>(1.0));

    let p_r = reconstruct_view(uv_r, load_depth_uv(uv_r), rev_z);
    let p_l = reconstruct_view(uv_l, load_depth_uv(uv_l), rev_z);
    let p_d = reconstruct_view(uv_d, load_depth_uv(uv_d), rev_z);
    let p_u = reconstruct_view(uv_u, load_depth_uv(uv_u), rev_z);

    let dx1 = p_r - p_c;
    let dx2 = p_c - p_l;
    let dy1 = p_d - p_c;
    let dy2 = p_c - p_u;
    let dpdx = select(dx2, dx1, dot(dx1, dx1) < dot(dx2, dx2));
    let dpdy = select(dy2, dy1, dot(dy1, dy1) < dot(dy2, dy2));

    var nrm = cross(dpdy, dpdx);
    let nlen2 = dot(nrm, nrm);
    if (nlen2 < 1e-8) {
        return vec3<f32>(0.0);
    }
    nrm *= inverseSqrt(nlen2);
    // Orient normal consistently toward camera (at origin).
    if (dot(nrm, -p_c) < 0.0) {
        nrm = -nrm;
    }
    return nrm;
}

fn eval_ssao(uv: vec2<f32>, px: vec2<f32>, p_c: vec3<f32>, nrm: vec3<f32>, dist: f32, rev_z: bool) -> f32 {
    let radius = u.params0.x;
    let bias = u.params0.y;
    let inv_r = 1.0 / max(radius, 1e-3);
    let thf = u.flags.z;
    let aspect = u.flags.w;
    let samples = max(8, i32(round(u.params1.x)));
    let base_angle = ign(px) * 6.2831853 + u.blur_rot.z;

    // Build orthonormal tangent basis around view-space normal.
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(nrm.y) > 0.9);
    let tangent = normalize(cross(up, nrm));
    let bitangent = cross(nrm, tangent);

    var occ = 0.0;
    for (var s = 0; s < samples; s = s + 1) {
        let fi = (f32(s) + 0.5) / f32(samples);
        let r_scale = mix(0.18, 1.0, fi * fi);
        let phi = base_angle + f32(s) * 2.39996323;
        let cos_theta = clamp(0.15 + 0.85 * ign(px + vec2<f32>(f32(s) * 11.7, 5.3)), 0.0, 1.0);
        let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));
        let hemi = tangent * (cos(phi) * sin_theta)
            + bitangent * (sin(phi) * sin_theta)
            + nrm * cos_theta;

        let sp_pred = p_c + hemi * (radius * r_scale);
        if (sp_pred.z <= 0.1) {
            continue;
        }
        let s_ndc = vec2<f32>(
            sp_pred.x / (aspect * thf * sp_pred.z),
            sp_pred.y / (thf * sp_pred.z),
        );
        let suv = vec2<f32>(s_ndc.x * 0.5 + 0.5, 0.5 - s_ndc.y * 0.5);
        if (suv.x < 0.0 || suv.x > 1.0 || suv.y < 0.0 || suv.y > 1.0) {
            continue;
        }
        let sd = load_depth_uv(suv);
        if (is_sky_or_2d(sd, rev_z)) {
            continue;
        }
        let sp = reconstruct_view(suv, sd, rev_z);
        let delta_z = sp_pred.z - sp.z;
        if (delta_z <= bias * max(dist * 0.08, 0.35)) {
            continue;
        }
        let range_check = smoothstep(0.0, 1.0, radius / max(abs(p_c.z - sp.z), 1e-3));
        let atten = clamp(1.0 - length(sp - p_c) * inv_r, 0.0, 1.0);
        occ += range_check * atten;
    }
    return clamp((occ / f32(samples)) * u.params0.z * 2.2, 0.0, 1.0);
}

fn eval_hbao_radius(
    uv: vec2<f32>,
    px: vec2<f32>,
    p_c: vec3<f32>,
    nrm: vec3<f32>,
    dist: f32,
    rev_z: bool,
    radius: f32,
    dirs: i32,
    steps: i32,
    bias: f32,
    rot_offset: f32,
) -> f32 {
    let inv_r = 1.0 / max(radius, 1e-3);
    let r2 = radius * radius;
    let inv_vp = 1.0 / max(u.target_size.zw, vec2<f32>(1.0));
    let screen_radius_px = clamp((radius / max(dist, 0.65)) * (u.target_size.w * 0.65), 6.0, 64.0);
    let uv_step_scale = (screen_radius_px * inv_vp) / f32(steps);
    let base_angle = ign(px) * 6.2831853 + u.blur_rot.z + rot_offset;
    let angle_step = 6.2831853 / f32(dirs);

    var occ = 0.0;
    for (var d = 0; d < dirs; d = d + 1) {
        let a = base_angle + angle_step * f32(d);
        let dir = vec2<f32>(cos(a), sin(a));
        let jitter = fract(ign(px + vec2<f32>(f32(d) * 17.3, 9.1))) * 0.65 + 0.35;

        var best = 0.0;
        for (var s = 1; s <= steps; s = s + 1) {
            let suv = uv + dir * uv_step_scale * (f32(s) - 1.0 + jitter);
            if (suv.x < 0.0 || suv.x > 1.0 || suv.y < 0.0 || suv.y > 1.0) {
                break;
            }
            let sd = load_depth_uv(suv);
            if (is_sky_or_2d(sd, rev_z)) {
                continue;
            }
            let sp = reconstruct_view(suv, sd, rev_z);
            let v = sp - p_c;
            let d2 = dot(v, v);
            if (d2 < 0.0025 || d2 > r2) {
                continue;
            }
            let d_len = sqrt(d2);
            let ndotv = dot(nrm, v) / d_len;
            if (ndotv <= bias) {
                continue;
            }
            let falloff = clamp(1.0 - d_len * inv_r, 0.0, 1.0);
            let contrib = clamp((ndotv - bias) / max(1.0 - bias, 1e-3), 0.0, 1.0) * falloff * falloff;
            best = max(best, contrib);
        }
        occ += best;
    }
    return occ / f32(dirs);
}

@fragment
fn fs_ao(i: VsOut) -> @location(0) vec2<f32> {
    let vp_uv = i.pos.xy / max(u.target_size.xy, vec2<f32>(1.0));
    let rev_z = u.flags.x > 0.5;
    let d_center = load_depth_uv(vp_uv);
    if (is_sky_or_2d(d_center, rev_z)) {
        return vec2<f32>(1.0, 1.0);
    }

    let p_c = reconstruct_view(vp_uv, d_center, rev_z);
    let dist = length(p_c);
    let fade_end = max(u.params1.w, 1.0);
    let norm_dist = clamp(dist / fade_end, 0.0, 1.0);
    let dist_fade = 1.0 - smoothstep(u.params1.z, fade_end, dist);
    if (dist_fade <= 0.001 || dist != dist) {
        return vec2<f32>(1.0, norm_dist);
    }

    let nrm = reconstruct_normal(vp_uv, p_c, rev_z);
    if (dot(nrm, nrm) < 0.5) {
        return vec2<f32>(1.0, norm_dist);
    }

    let mode = u32(round(u.flags.y));
    var occ = 0.0;
    if (mode == 1u) {
        occ = eval_ssao(vp_uv, i.pos.xy, p_c, nrm, dist, rev_z);
    } else if (mode == 2u) {
        let dirs = max(2, i32(round(u.params1.x)));
        let steps = max(2, i32(round(u.params1.y)));
        occ = clamp(eval_hbao_radius(vp_uv, i.pos.xy, p_c, nrm, dist, rev_z, u.params0.x, dirs, steps, u.params0.y, 0.0) * u.params0.z, 0.0, 1.0);
    } else {
        // HBAO+: dual-radius horizon AO (tight contact crevices + wider architectural occlusion).
        let dirs = max(4, i32(round(u.params1.x)));
        let steps = max(3, i32(round(u.params1.y)));
        let occ_near = eval_hbao_radius(vp_uv, i.pos.xy, p_c, nrm, dist, rev_z, u.blur_rot.w, dirs, steps, u.params0.y * 0.85, 0.0);
        let occ_wide = eval_hbao_radius(vp_uv, i.pos.xy, p_c, nrm, dist, rev_z, u.params0.x, dirs, steps, u.params0.y, 0.3926991);
        occ = clamp((occ_near * 0.58 + occ_wide * 0.62) * u.params0.z, 0.0, 1.0);
    }

    let ao = pow(clamp(1.0 - occ, 0.0, 1.0), u.params0.w);
    return vec2<f32>(mix(1.0, ao, dist_fade), norm_dist);
}

@fragment
fn fs_ao_blur(i: VsOut) -> @location(0) vec2<f32> {
    let uv = i.pos.xy / max(u.target_size.xy, vec2<f32>(1.0));
    let center = textureSampleLevel(ao_tex, ao_sampler, uv, 0.0).rg;
    let step_uv = u.blur_rot.xy;

    // 7-tap separable edge-aware bilateral Gaussian blur (from LCS hbao.hlsl).
    let w0 = 0.266346;
    let w1 = 0.215007;
    let w2 = 0.113806;
    let w3 = 0.038014;
    var sum = center.r * w0;
    var w_sum = w0;

    let off1 = step_uv * 1.0;
    let sp1 = textureSampleLevel(ao_tex, ao_sampler, clamp(uv + off1, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rg;
    let sn1 = textureSampleLevel(ao_tex, ao_sampler, clamp(uv - off1, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rg;
    let bwp1 = exp(-abs(sp1.g - center.g) * 140.0) * w1;
    let bwn1 = exp(-abs(sn1.g - center.g) * 140.0) * w1;
    sum += sp1.r * bwp1 + sn1.r * bwn1;
    w_sum += bwp1 + bwn1;

    let off2 = step_uv * 2.0;
    let sp2 = textureSampleLevel(ao_tex, ao_sampler, clamp(uv + off2, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rg;
    let sn2 = textureSampleLevel(ao_tex, ao_sampler, clamp(uv - off2, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rg;
    let bwp2 = exp(-abs(sp2.g - center.g) * 140.0) * w2;
    let bwn2 = exp(-abs(sn2.g - center.g) * 140.0) * w2;
    sum += sp2.r * bwp2 + sn2.r * bwn2;
    w_sum += bwp2 + bwn2;

    let off3 = step_uv * 3.0;
    let sp3 = textureSampleLevel(ao_tex, ao_sampler, clamp(uv + off3, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rg;
    let sn3 = textureSampleLevel(ao_tex, ao_sampler, clamp(uv - off3, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rg;
    let bwp3 = exp(-abs(sp3.g - center.g) * 140.0) * w3;
    let bwn3 = exp(-abs(sn3.g - center.g) * 140.0) * w3;
    sum += sp3.r * bwp3 + sn3.r * bwn3;
    w_sum += bwp3 + bwn3;

    return vec2<f32>(sum / max(w_sum, 1e-4), center.g);
}

@fragment
fn fs_ao_apply(i: VsOut) -> @location(0) vec4<f32> {
    let vp_uv = i.pos.xy / max(u.target_size.zw, vec2<f32>(1.0));
    let rev_z = u.flags.x > 0.5;
    let depth = load_depth_uv(vp_uv);
    if (is_sky_or_2d(depth, rev_z)) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }

    // Depth-aware 2x2 bilateral upsample from AO buffer (from LCS hbao.hlsl).
    let p_c = reconstruct_view(vp_uv, depth, rev_z);
    let dist_c = clamp(length(p_c) / max(u.params1.w, 1.0), 0.0, 1.0);
    let ao_px_f = vp_uv * u.target_size.xy - 0.5;
    let ao_base = vec2<i32>(floor(ao_px_f));
    let frac_uv = clamp(ao_px_f - vec2<f32>(ao_base), vec2<f32>(0.0), vec2<f32>(1.0));
    let ao_max = max(vec2<i32>(u.target_size.xy) - vec2<i32>(1), vec2<i32>(0));

    var sum = 0.0;
    var w_sum = 0.0;
    for (var oy = 0; oy <= 1; oy = oy + 1) {
        for (var ox = 0; ox <= 1; ox = ox + 1) {
            let tap = clamp(ao_base + vec2<i32>(ox, oy), vec2<i32>(0), ao_max);
            let s = textureLoad(ao_tex, tap, 0).rg;
            let bx = select(frac_uv.x, 1.0 - frac_uv.x, ox == 0);
            let by = select(frac_uv.y, 1.0 - frac_uv.y, oy == 0);
            let dw = exp(-abs(s.g - dist_c) * 180.0);
            let w = bx * by * dw + 1e-4;
            sum += s.r * w;
            w_sum += w;
        }
    }
    let ao = clamp(sum / max(w_sum, 1e-4), 0.18, 1.0);
    return vec4<f32>(ao, ao, ao, 1.0);
}
