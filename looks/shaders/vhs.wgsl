// VHS tape: the surface as a worn tape plays it. Lines jitter sideways, colour bleeds past
// edges, scanlines and grain sit over everything, a tracking band rolls down the picture
// tearing it as it passes, and now and then a line drops out white.
// @param scanline = 3.0
// @param scan_depth = 0.3
// @param noise = 0.1
// @param bleed = 2.5
// @param jitter = 1.2
// @param roll = 1.0
// @param tear = 16.0
// @param dropout = 1.0
// @param vignette = 0.6
// @param tint = [1.0, 1.0, 1.0, 0.0]

fn vhs_hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = u_rune.time;
    let size = max(u_rune.size, vec2<f32>(1.0));
    let pt = in.uv * size;
    // 30 tape frames a second: the noise and jitter step, the band glides.
    let frame = floor(t * 30.0);
    let line = floor(pt.y / 1.5);

    // The tracking band rolls down and off, then comes round again.
    let band_y = fract(t * 0.07 * p_roll()) * 1.6 - 0.3;
    let d = in.uv.y - band_y;
    let band = exp(-d * d / 0.0016);

    // Each line slips sideways a little; in the band, a lot.
    let wobble = (vhs_hash(vec2<f32>(line, frame)) - 0.5) * p_jitter();
    let tear = band * (vhs_hash(vec2<f32>(line * 0.37, frame + 3.0)) - 0.2) * p_tear();
    let uv = vec2<f32>(in.uv.x + (wobble + tear) / size.x, in.uv.y);

    // Colour bleeds: red lags, blue leads, and the picture smears right.
    let b = p_bleed() / size.x;
    let base = rune_sample_srgb(uv);
    let smear = (rune_sample_srgb(uv - vec2<f32>(b, 0.0)) + rune_sample_srgb(uv - vec2<f32>(2.0 * b, 0.0))) * 0.5;
    var rgb = vec3<f32>(
        rune_sample_srgb(uv - vec2<f32>(1.2 * b, 0.0)).r,
        base.g,
        rune_sample_srgb(uv + vec2<f32>(b, 0.0)).b,
    );
    rgb = mix(rgb, max(rgb, smear.rgb), 0.3);
    let alpha = max(base.a, smear.a * 0.85);

    // Washed-out tape: a little less colour, lifted blacks.
    let luma = dot(rgb, vec3<f32>(0.299, 0.587, 0.114));
    rgb = mix(vec3<f32>(luma), rgb, 0.8) * 0.94 + 0.03;
    rgb = mix(rgb, rgb * p_tint().rgb, p_tint().a);

    // Scanlines.
    let s = 0.5 + 0.5 * cos(pt.y * 6.2831853 / max(p_scanline(), 0.5));
    rgb *= 1.0 - p_scan_depth() * s;

    // Grain, and the band's snow.
    let grain = vhs_hash(floor(pt * 1.5) + vec2<f32>(frame * 17.0, frame * 31.0)) - 0.5;
    rgb += grain * p_noise();
    let snow = vhs_hash(vec2<f32>(floor(pt.x * 0.5), line + frame * 7.0));
    rgb = mix(rgb, vec3<f32>(snow), band * 0.25);
    rgb += band * 0.06;

    // Now and then a line drops out: a white streak part of the way across.
    let drop = vhs_hash(vec2<f32>(line, floor(t * 12.0)));
    let start = vhs_hash(vec2<f32>(line + 1.0, floor(t * 12.0)));
    if (drop > 1.0 - 0.004 * p_dropout() && in.uv.x > start && in.uv.x < start + 0.35) {
        rgb = mix(rgb, vec3<f32>(0.95), 0.75);
    }

    // The tube's dark corners.
    let v = in.uv * (1.0 - in.uv);
    let vig = clamp(pow(v.x * v.y * 16.0, 0.3), 0.0, 1.0);
    rgb *= mix(1.0, vig, p_vignette());

    return rune_from_srgb(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), alpha));
}
