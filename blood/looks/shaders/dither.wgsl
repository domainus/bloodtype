// One-bit print: the surface in two inks, shaded by an ordered (Bayer) dither, like a
// newspaper or an early Mac.
// @param ink = "#111111"
// @param paper = "#f2efe6"
// @param size = 1.0
// @param contrast = 1.2

fn bayer4(p: vec2<i32>) -> f32 {
    var m = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
    let i = (p.y & 3) * 4 + (p.x & 3);
    return (m[i] + 0.5) / 16.0;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let src = rune_sample_srgb(in.uv);
    let l = clamp((dot(src.rgb, vec3<f32>(0.299, 0.587, 0.114)) - 0.5) * p_contrast() + 0.5, 0.0, 1.0);
    let cell = vec2<i32>(floor(in.pos.xy / max(p_size() * u_rune.scale, 1.0)));
    let on = l > bayer4(cell);
    let c = select(p_ink(), p_paper(), on);
    return rune_from_srgb(vec4<f32>(c.rgb, src.a * c.a));
}
