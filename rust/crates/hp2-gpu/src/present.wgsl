struct PresentUniforms {
    brightness: f32,
    contrast: f32,
    saturation: f32,
    warmth: f32,
    vignette: f32,
    colorblind_mode: u32,
    colorblind_strength: f32,
    sharpen: f32,
    texel_w: f32,
    texel_h: f32,
    aa_mode: u32,   // 0=off, 1=FXAA, 2=SMAA-style morphological AA
    upscaler: u32,  // 0=off, 1=FSR 1.0 (EASU + RCAS)
    bloom: f32,
    vibrance: f32,
    grain: f32,
    tick: f32,
    part: vec2<f32>, // how much of the picture is shown, about its middle
    pad: vec2<f32>,
}

@group(0) @binding(0) var fb_tex: texture_2d<f32>;
@group(0) @binding(1) var fb_sampler: sampler;
@group(0) @binding(2) var<uniform> params: PresentUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(2.0, 1.0),
        vec2<f32>(0.0, -1.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = 0.5 + (uvs[idx] - 0.5) * params.part;
    return out;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn sample_tex(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(fb_tex, fb_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
}

// FSR 1.0 EASU-inspired edge-adaptive directional spatial upscaler.
fn sample_easu(uv: vec2<f32>, ts: vec2<f32>) -> vec3<f32> {
    let p = uv / ts - 0.5;
    let fp = floor(p);
    let f = p - fp;
    let base = (fp + 0.5) * ts;

    let cN  = sample_tex(base + vec2<f32>(0.0, -1.0) * ts);
    let cW  = sample_tex(base + vec2<f32>(-1.0, 0.0) * ts);
    let cC  = sample_tex(base);
    let cE  = sample_tex(base + vec2<f32>(1.0, 0.0) * ts);
    let cS  = sample_tex(base + vec2<f32>(0.0, 1.0) * ts);
    let cNE = sample_tex(base + vec2<f32>(1.0, -1.0) * ts);
    let cNW = sample_tex(base + vec2<f32>(-1.0, -1.0) * ts);
    let cSE = sample_tex(base + vec2<f32>(1.0, 1.0) * ts);
    let cSW = sample_tex(base + vec2<f32>(-1.0, 1.0) * ts);

    // Local edge direction & anisotropy from luminance gradient.
    let gx = (luma(cE) - luma(cW)) * 2.0 + (luma(cNE) - luma(cNW)) + (luma(cSE) - luma(cSW));
    let gy = (luma(cS) - luma(cN)) * 2.0 + (luma(cSW) - luma(cNW)) + (luma(cSE) - luma(cNE));
    let glen = sqrt(gx * gx + gy * gy);
    let dir = select(vec2<f32>(1.0, 0.0), vec2<f32>(-gy, gx) / glen, glen > 1e-4);
    let stretch = 1.0 + clamp(glen * 2.5, 0.0, 1.0);
    let lobe = -0.25 - 0.15 * clamp(glen * 2.0, 0.0, 1.0);

    var acc = vec3<f32>(0.0);
    var wsum = 0.0;
    let offs = array<vec2<f32>, 9>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0,  0.0), vec2<f32>(0.0,  0.0), vec2<f32>(1.0,  0.0),
        vec2<f32>(-1.0,  1.0), vec2<f32>(0.0,  1.0), vec2<f32>(1.0,  1.0),
    );
    let cols = array<vec3<f32>, 9>(cNW, cN, cNE, cW, cC, cE, cSW, cS, cSE);
    for (var i = 0; i < 9; i = i + 1) {
        let d = offs[i] - f;
        let along = dot(d, dir) / stretch;
        let across = dot(d, vec2<f32>(-dir.y, dir.x)) * stretch;
        let r2 = clamp(along * along + across * across, 0.0, 2.0);
        let w = (1.0 - r2 * 0.5) * (1.0 + lobe * r2);
        let wc = max(w, 0.0);
        acc = acc + cols[i] * wc;
        wsum = wsum + wc;
    }
    let out_c = select(cC, acc / wsum, wsum > 1e-4);
    // Clamp ringing to the local 2x2 quad neighborhood.
    let mn = min(min(cC, cE), min(cS, cSE));
    let mx = max(max(cC, cE), max(cS, cSE));
    return clamp(out_c, mn, mx);
}

// FXAA 3.11-style luma edge anti-aliasing.
fn sample_fxaa(uv: vec2<f32>, ts: vec2<f32>) -> vec3<f32> {
    let cM  = sample_tex(uv);
    let cNW = sample_tex(uv + vec2<f32>(-1.0, -1.0) * ts);
    let cNE = sample_tex(uv + vec2<f32>( 1.0, -1.0) * ts);
    let cSW = sample_tex(uv + vec2<f32>(-1.0,  1.0) * ts);
    let cSE = sample_tex(uv + vec2<f32>( 1.0,  1.0) * ts);

    let lM  = luma(cM);
    let lNW = luma(cNW);
    let lNE = luma(cNE);
    let lSW = luma(cSW);
    let lSE = luma(cSE);

    let lMin = min(lM, min(min(lNW, lNE), min(lSW, lSE)));
    let lMax = max(lM, max(max(lNW, lNE), max(lSW, lSE)));
    if ((lMax - lMin) < max(0.0312, lMax * 0.125)) {
        return cM;
    }

    var dir = vec2<f32>(
        -((lNW + lNE) - (lSW + lSE)),
         ((lNW + lSW) - (lNE + lSE)),
    );
    let dir_reduce = max((lNW + lNE + lSW + lSE) * (0.25 * 0.125), 1.0 / 128.0);
    let rcp_dir = 1.0 / (min(abs(dir.x), abs(dir.y)) + dir_reduce);
    dir = clamp(dir * rcp_dir, vec2<f32>(-8.0), vec2<f32>(8.0)) * ts;

    let rgbA = 0.5 * (
        sample_tex(uv + dir * (1.0 / 3.0 - 0.5)) +
        sample_tex(uv + dir * (2.0 / 3.0 - 0.5))
    );
    let rgbB = rgbA * 0.5 + 0.25 * (
        sample_tex(uv + dir * -0.5) +
        sample_tex(uv + dir *  0.5)
    );
    let lB = luma(rgbB);
    return select(rgbB, rgbA, lB < lMin || lB > lMax);
}

// Single-pass SMAA-style morphological edge-directed anti-aliasing (luma+chroma edges + span search).
fn edge_delta(a: vec3<f32>, b: vec3<f32>) -> f32 {
    let d = abs(a - b);
    return max(max(d.r, d.g), d.b);
}

fn sample_smaa(uv: vec2<f32>, ts: vec2<f32>) -> vec3<f32> {
    let thresh = 0.06;
    let c  = sample_tex(uv);
    let cL = sample_tex(uv + vec2<f32>(-1.0,  0.0) * ts);
    let cR = sample_tex(uv + vec2<f32>( 1.0,  0.0) * ts);
    let cU = sample_tex(uv + vec2<f32>( 0.0, -1.0) * ts);
    let cD = sample_tex(uv + vec2<f32>( 0.0,  1.0) * ts);

    let eL = edge_delta(c, cL);
    let eR = edge_delta(c, cR);
    let eU = edge_delta(c, cU);
    let eD = edge_delta(c, cD);
    let eMax = max(max(eL, eR), max(eU, eD));
    if (eMax < thresh) {
        return c;
    }

    let horiz = max(eU, eD) >= max(eL, eR);
    let step_axis = select(vec2<f32>(0.0, ts.y), vec2<f32>(ts.x, 0.0), horiz);
    let perp_col = select(
        select(cR, cL, eL > eR),
        select(cD, cU, eU > eD),
        horiz,
    );
    var neg_len = 0.0;
    var pos_len = 0.0;
    for (var s = 1; s <= 6; s = s + 1) {
        let off = step_axis * f32(s);
        if (neg_len == f32(s - 1) && edge_delta(sample_tex(uv - off), c) < thresh * 1.4) {
            neg_len = f32(s);
        }
        if (pos_len == f32(s - 1) && edge_delta(sample_tex(uv + off), c) < thresh * 1.4) {
            pos_len = f32(s);
        }
    }
    let span = max(neg_len + pos_len + 1.0, 1.0);
    let dist_to_end = min(neg_len, pos_len);
    let w = clamp(0.5 - dist_to_end / span, 0.0, 0.45) * smoothstep(thresh, thresh * 3.0, eMax);
    return mix(c, perp_col, w);
}

// AMD FSR 1.0 RCAS-style 5-tap contrast-adaptive sharpening.
fn apply_rcas(uv: vec2<f32>, c: vec3<f32>, ts: vec2<f32>, strength: f32) -> vec3<f32> {
    if (strength <= 0.001) {
        return c;
    }
    let n = sample_tex(uv + vec2<f32>( 0.0, -1.0) * ts);
    let s = sample_tex(uv + vec2<f32>( 0.0,  1.0) * ts);
    let w = sample_tex(uv + vec2<f32>(-1.0,  0.0) * ts);
    let e = sample_tex(uv + vec2<f32>( 1.0,  0.0) * ts);
    let mn = min(min(n, s), min(w, e));
    let mx = max(max(n, s), max(w, e));
    let amp = clamp(min(mn, 1.0 - mx) / max(mx, vec3<f32>(1e-4)), vec3<f32>(0.0), vec3<f32>(1.0));
    let peak = -0.18 * clamp(strength, 0.0, 1.0);
    let k = sqrt(amp) * peak;
    return clamp((c + k * (n + s + w + e)) / (1.0 + 4.0 * k), vec3<f32>(0.0), vec3<f32>(1.0));
}

// What an eye without one kind of cone sees (Machado et al. 2009), and what it misses moved to where it can see it.
fn apply_colorblind(c: vec3<f32>, mode: u32, strength: f32) -> vec3<f32> {
    if (mode == 0u || strength <= 0.0) {
        return c;
    }
    var seen: vec3<f32>;
    if (mode == 1u) {
        seen = vec3<f32>(dot(c, vec3<f32>(0.152286, 1.052583, -0.204868)), dot(c, vec3<f32>(0.114503, 0.786281, 0.099216)),
                         dot(c, vec3<f32>(-0.003882, -0.048116, 1.051998)));
    } else if (mode == 2u) {
        seen = vec3<f32>(dot(c, vec3<f32>(0.367322, 0.860646, -0.227968)), dot(c, vec3<f32>(0.280085, 0.672501, 0.047413)),
                         dot(c, vec3<f32>(-0.011820, 0.042940, 0.968881)));
    } else {
        seen = vec3<f32>(dot(c, vec3<f32>(1.255528, -0.076749, -0.178779)), dot(c, vec3<f32>(-0.078411, 0.930809, 0.147602)),
                         dot(c, vec3<f32>(0.004733, 0.691367, 0.303900)));
    }
    let lost = c - seen;
    let moved = select(vec3<f32>(0.0, 0.7 * lost.r + lost.g, 0.7 * lost.r + lost.b),
                       vec3<f32>(lost.r + 0.7 * lost.b, lost.g + 0.7 * lost.b, 0.0), mode == 3u);
    return c + moved * clamp(strength, 0.0, 1.0);
}

// The light round bright things: a wide, soft gathering of what is brighter than its surroundings should be.
fn halo(uv: vec2<f32>, pixel: vec2<f32>, turn: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var all = 0.0;
    let reach = vec2<f32>(pixel.x / pixel.y, 1.0) * 0.075;
    for (var i = 0; i < 48; i++) {
        let far = sqrt((f32(i) + 0.5) / 48.0);
        let a = f32(i) * 2.399963 + turn;
        let w = exp(-far * far * 3.0);
        let c = sample_tex(uv + vec2<f32>(cos(a), sin(a)) * far * reach);
        sum += c * smoothstep(0.55, 0.95, max(c.r, max(c.g, c.b))) * w;
        all += w;
    }
    return sum / all;
}

fn chance(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fs_present(in: VsOut) -> @location(0) vec4<f32> {
    let pixel = fwidth(in.uv);
    let ts = vec2<f32>(params.texel_w, params.texel_h);
    var col: vec3<f32>;
    if (params.upscaler == 1u) {
        col = sample_easu(in.uv, ts);
    } else if (params.aa_mode == 1u) {
        col = sample_fxaa(in.uv, ts);
    } else if (params.aa_mode == 2u) {
        col = sample_smaa(in.uv, ts);
    } else {
        col = textureSample(fb_tex, fb_sampler, in.uv).rgb;
    }
    if (params.upscaler == 1u && params.aa_mode == 1u) {
        col = mix(col, sample_fxaa(in.uv, ts), 0.5);
    } else if (params.upscaler == 1u && params.aa_mode == 2u) {
        col = mix(col, sample_smaa(in.uv, ts), 0.5);
    }
    let eff_sharp = select(params.sharpen, max(params.sharpen, 0.55), params.upscaler == 1u);
    col = apply_rcas(in.uv, col, ts, eff_sharp);

    if (params.bloom > 0.0) {
        let turn = fract(52.9829189 * fract(dot(floor(in.pos.xy), vec2<f32>(0.06711056, 0.00583715)))) * 6.2832;
        // Laid over as light, so that what is white already stays as it is
        col = 1.0 - (1.0 - col) * (1.0 - min(halo(in.uv, pixel, turn) * params.bloom * 1.6, vec3<f32>(1.0)));
    }

    // Brightness / contrast around 0.5
    let b = (params.brightness - 0.5) * 0.5;
    let ctr = params.contrast * 2.0;
    col = (col - 0.5) * ctr + 0.5 + b;

    // Saturation
    let lv = luma(col);
    col = mix(vec3<f32>(lv), col, params.saturation);

    // Dull colours more than the vivid
    let vivid = max(col.r, max(col.g, col.b)) - min(col.r, min(col.g, col.b));
    col = mix(vec3<f32>(luma(col)), col, 1.0 + params.vibrance * 1.2 * (1.0 - clamp(vivid, 0.0, 1.0)));

    // Warmth shift
    let w = (params.warmth - 0.5) * 0.2;
    col.r = col.r + w;
    col.b = col.b - w;

    // Vignette
    if (params.vignette > 0.0) {
        let d = length((in.uv - 0.5) / params.part);
        let vig = 1.0 - smoothstep(0.35, 0.85, d) * params.vignette;
        col = col * vig;
    }

    col = apply_colorblind(col, params.colorblind_mode, params.colorblind_strength);
    if (params.grain > 0.0) {
        // Most where it is neither black nor white, as on film
        let shade = clamp(luma(col), 0.0, 1.0);
        let speck = chance(floor(in.pos.xy) + params.tick * vec2<f32>(7.31, 3.17)) - 0.5;
        col += speck * params.grain * 0.28 * (0.35 + 2.6 * shade * (1.0 - shade));
    }
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
