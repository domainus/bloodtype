// An old CRT monitor: the picture bulges toward you, sits behind an RGB phosphor mask and
// scanlines, glows a little, and darkens toward the tube's edges.
// @param bulge = 0.06
// @param scanline = 2.5
// @param scan_depth = 0.35
// @param mask = 0.25
// @param glow = 0.35
// @param vignette = 0.7
// @param flicker = 0.03

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let size = max(u_rune.size, vec2<f32>(1.0));
    // Barrel distortion about the middle.
    let c = in.uv * 2.0 - 1.0;
    let r2 = dot(c, c);
    let uv = (c * (1.0 + p_bulge() * r2)) * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return vec4<f32>(0.0);
    }
    let src = rune_sample_srgb(uv);
    var rgb = src.rgb;
    // A soft bloom from four neighbours.
    let o = 1.5 / size;
    let bloom = (rune_sample_srgb(uv + vec2<f32>(o.x, 0.0)).rgb + rune_sample_srgb(uv - vec2<f32>(o.x, 0.0)).rgb
        + rune_sample_srgb(uv + vec2<f32>(0.0, o.y)).rgb + rune_sample_srgb(uv - vec2<f32>(0.0, o.y)).rgb) * 0.25;
    rgb += bloom * p_glow() * 0.6;
    let pt = uv * size;
    // Scanlines and the phosphor mask (red, green, blue columns).
    rgb *= 1.0 - p_scan_depth() * (0.5 + 0.5 * cos(pt.y * 6.2831853 / max(p_scanline(), 0.5)));
    let col = i32(floor(in.pos.x)) % 3;
    var m = vec3<f32>(1.0 - p_mask());
    if (col == 0) { m.r = 1.0; } else if (col == 1) { m.g = 1.0; } else { m.b = 1.0; }
    rgb *= m * (1.0 + p_mask() * 0.5);
    rgb *= 1.0 - p_flicker() * (0.5 + 0.5 * sin(u_rune.time * 120.0));
    let v = uv * (1.0 - uv);
    rgb *= mix(1.0, clamp(pow(v.x * v.y * 16.0, 0.35), 0.0, 1.0), p_vignette());
    return rune_from_srgb(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), src.a));
}
