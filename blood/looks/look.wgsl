// A theme's shaders and glow, over a window's finished frame: the Rust app's own four
// (`crates/rycast-ui/themes/shaders/*.wgsl`) in one, and rune-fx's soft glow, which the shader sees as
// part of the picture. `looks/to-headers` turns this into what `ui`'s two hosts compile
// (`patches/ui-looks.patch`); run it after a change here.
//
// `look` in order, as `app/looks.blood` packs it:
//   0  which shader (0 none, 1 vhs, 2 crt, 3 dither, 4 hologram), seconds, pixels a point, -
//   1  the surface in pixels: x, y, w, h. Outside it the frame stays as it is.
//   2  the glow's colour in linear light, and its radius in points (0: no glow)
//   3  the glow's hot core in linear light, and its strength
//   4  the glow's share inside the edge, how much it covers, how hot; the surface's corner radius
//   5+ the shader's parameters
struct Look { v: array<vec4<f32>, 9> }
@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var near: sampler;

struct At { @builtin(position) pos: vec4<f32> }

@vertex
fn look_vertex(@builtin(vertex_index) i: u32) -> At {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return At(vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0));
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let v = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));
}
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let v = max(c, vec3<f32>(0.0));
    return select(pow((v + 0.055) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));
}
fn from_srgb(c: vec4<f32>) -> vec4<f32> { return vec4<f32>(to_linear(c.rgb) * c.a, c.a); }
fn bump(x: f32, w: f32) -> f32 { return exp(-(x * x) / max(w * w, 0.000001)); }

// rune-fx's `glow.wgsl`, its soft kind inside the shape: the light at `px`, premultiplied.
fn glow(px: vec2<f32>) -> vec4<f32> {
    let radius = look.v[2].w;
    let points = look.v[0].z;
    let half_size = look.v[1].zw * 0.5 / points;
    let q = abs((px - look.v[1].xy) / points - half_size) - half_size + look.v[4].w;
    let away = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - look.v[4].w;
    let d = min(away, 0.0);
    let hot = bump(0.0, 0.3 * radius) * look.v[4].z;
    let light = look.v[4].x * 0.7 * exp(d / (0.4 * radius));
    // None past the surface's round corners, or they would fill in.
    let e = (1.0 - exp(-light * look.v[3].w * 1.1)) * clamp(0.5 - away * points, 0.0, 1.0);
    return vec4<f32>(mix(look.v[2].rgb, look.v[3].rgb, hot * 0.8) * e, e * look.v[4].y);
}

// The surface at `uv`, straight sRGB; nothing outside it.
fn surface(uv: vec2<f32>) -> vec4<f32> {
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { return vec4<f32>(0.0); }
    let px = look.v[1].xy + uv * look.v[1].zw;
    var c = textureSampleLevel(frame, near, px / vec2<f32>(textureDimensions(frame)), 0.0);
    if (look.v[2].w > 0.0) {
        let g = glow(px);
        c = vec4<f32>(c.rgb * (1.0 - g.a) + g.rgb, c.a + g.a * (1.0 - c.a));
    }
    if (c.a <= 0.0) { return vec4<f32>(0.0); }
    return vec4<f32>(to_srgb(c.rgb / c.a), c.a);
}

fn hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
// A frame's number for `hash`, kept small: `sin` of a large number has no fraction left to be random by.
fn step_of(t: f32, rate: f32) -> f32 { let n = floor(t * rate); return n - 101.0 * floor(n / 101.0); }
fn hash1(x: f32) -> f32 { return fract(sin(x * 91.7) * 43758.5453); }

// 5: scanline, scan depth, noise, bleed  6: jitter, roll, tear, dropout  7: tint  8: vignette
fn vhs(at: vec2<f32>, size: vec2<f32>, t: f32) -> vec4<f32> {
    let a = look.v[5];
    let b = look.v[6];
    let tint = look.v[7];
    let pt = at * size;
    let step30 = step_of(t, 30.0);
    let line = floor(pt.y / 1.5);
    let d = at.y - (fract(t * 0.07 * b.y) * 1.6 - 0.3);
    let band = exp(-d * d / 0.0016);
    let wobble = (hash(vec2<f32>(line, step30)) - 0.5) * b.x;
    let tear = band * (hash(vec2<f32>(line * 0.37, step30 + 3.0)) - 0.2) * b.z;
    let uv = vec2<f32>(at.x + (wobble + tear) / size.x, at.y);
    let bleed = a.w / size.x;
    let base = surface(uv);
    let smear = (surface(uv - vec2<f32>(bleed, 0.0)) + surface(uv - vec2<f32>(2.0 * bleed, 0.0))) * 0.5;
    var rgb = vec3<f32>(surface(uv - vec2<f32>(1.2 * bleed, 0.0)).r, base.g, surface(uv + vec2<f32>(bleed, 0.0)).b);
    rgb = mix(rgb, max(rgb, smear.rgb), 0.3);
    let alpha = max(base.a, smear.a * 0.85);
    let luma = dot(rgb, vec3<f32>(0.299, 0.587, 0.114));
    rgb = mix(vec3<f32>(luma), rgb, 0.8) * 0.94 + 0.03;
    rgb = mix(rgb, rgb * tint.rgb, tint.a);
    rgb *= 1.0 - a.y * (0.5 + 0.5 * cos(pt.y * 6.2831853 / max(a.x, 0.5)));
    rgb += (hash(floor(pt * 1.5) + vec2<f32>(step30 * 17.0, step30 * 31.0)) - 0.5) * a.z;
    rgb = mix(rgb, vec3<f32>(hash(vec2<f32>(floor(pt.x * 0.5), line + step30 * 7.0))), band * 0.25) + band * 0.06;
    let drop = hash(vec2<f32>(line, step_of(t, 12.0)));
    let start = hash(vec2<f32>(line + 1.0, step_of(t, 12.0)));
    if (drop > 1.0 - 0.004 * b.w && at.x > start && at.x < start + 0.35) { rgb = mix(rgb, vec3<f32>(0.95), 0.75); }
    let v = at * (1.0 - at);
    rgb *= mix(1.0, clamp(pow(max(v.x * v.y * 16.0, 0.0), 0.3), 0.0, 1.0), look.v[8].x);
    return vec4<f32>(rgb, alpha);
}

// 5: bulge, scanline, scan depth, mask  6: glow, vignette, flicker
fn crt(at: vec2<f32>, size: vec2<f32>, t: f32, column: f32) -> vec4<f32> {
    let a = look.v[5];
    let b = look.v[6];
    let c = at * 2.0 - 1.0;
    let uv = c * (1.0 + a.x * dot(c, c)) * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { return vec4<f32>(0.0); }
    let src = surface(uv);
    let o = 1.5 / size;
    let bloom = (surface(uv + vec2<f32>(o.x, 0.0)).rgb + surface(uv - vec2<f32>(o.x, 0.0)).rgb
        + surface(uv + vec2<f32>(0.0, o.y)).rgb + surface(uv - vec2<f32>(0.0, o.y)).rgb) * 0.25;
    var rgb = src.rgb + bloom * b.x * 0.6;
    rgb *= 1.0 - a.z * (0.5 + 0.5 * cos(uv.y * size.y * 6.2831853 / max(a.y, 0.5)));
    let third = floor(column) - 3.0 * floor(floor(column) / 3.0);
    let lit = vec3<f32>(f32(third < 0.5), f32(third > 0.5 && third < 1.5), f32(third > 1.5));
    rgb *= mix(vec3<f32>(1.0 - a.w), vec3<f32>(1.0), lit) * (1.0 + a.w * 0.5);
    rgb *= 1.0 - b.z * (0.5 + 0.5 * sin(t * 120.0));
    let v = uv * (1.0 - uv);
    rgb *= mix(1.0, clamp(pow(max(v.x * v.y * 16.0, 0.0), 0.35), 0.0, 1.0), b.y);
    return vec4<f32>(rgb, src.a);
}

// One threshold of the 4 by 4 Bayer matrix, worked out from the cell's bits.
fn bayer(p: vec2<u32>) -> f32 {
    let x = p.x & 3u;
    let y = p.y & 3u;
    let z = x ^ y;
    let m = ((z & 1u) << 3u) | ((y & 1u) << 2u) | (z & 2u) | (y >> 1u);
    return (f32(m) + 0.5) / 16.0;
}

// 5: ink  6: paper  7: size, contrast
fn dither(at: vec2<f32>, px: vec2<f32>) -> vec4<f32> {
    let src = surface(at);
    let l = clamp((dot(src.rgb, vec3<f32>(0.299, 0.587, 0.114)) - 0.5) * look.v[7].y + 0.5, 0.0, 1.0);
    let cell = vec2<u32>(floor(px / max(look.v[7].x * look.v[0].z, 1.0)));
    let c = select(look.v[5], look.v[6], l > bayer(cell));
    return vec4<f32>(c.rgb, src.a * c.a);
}

// 5: hue  6: bands, speed, flicker, split
fn hologram(at: vec2<f32>, size: vec2<f32>, t: f32) -> vec4<f32> {
    let hue = look.v[5].rgb;
    let k = look.v[6];
    let off = (k.w + step(0.93, hash1(step_of(t, 8.0))) * 6.0) / size.x;
    let a = surface(at - vec2<f32>(off, 0.0));
    let b = surface(at + vec2<f32>(off, 0.0));
    let src = surface(at);
    let l = max(dot(src.rgb, vec3<f32>(0.3, 0.59, 0.11)), max(a.r, b.b) * 0.6);
    let band = 0.5 + 0.5 * sin(at.y * size.y * 0.35 - t * 6.0 * k.y);
    let s = fract(at.y + t * 0.15 * k.y) - 0.5;
    var rgb = hue * (0.25 + 1.1 * l) * (1.0 - k.x * 0.5 * band) + exp(-s * s * 60.0) * 0.25 * hue;
    let edge = min(min(at.x, 1.0 - at.x) * size.x, min(at.y, 1.0 - at.y) * size.y);
    rgb += hue * exp(-edge / 6.0) * 0.6;
    rgb *= 1.0 - k.z * hash1(step_of(t, 24.0));
    return vec4<f32>(rgb, max(src.a, max(a.a, b.a)) * (0.82 + 0.18 * band));
}

@fragment
fn look_fragment(in: At) -> @location(0) vec4<f32> {
    let r = look.v[1];
    let at = (in.pos.xy - r.xy) / r.zw;
    if (at.x < 0.0 || at.x > 1.0 || at.y < 0.0 || at.y > 1.0) {
        return textureSampleLevel(frame, near, in.pos.xy / vec2<f32>(textureDimensions(frame)), 0.0);
    }
    let size = max(r.zw / look.v[0].z, vec2<f32>(1.0));
    let kind = look.v[0].x;
    let t = look.v[0].y;
    var c = vec4<f32>(0.0);
    if (kind < 0.5) { c = surface(at); }
    else if (kind < 1.5) { c = vhs(at, size, t); }
    else if (kind < 2.5) { c = crt(at, size, t, in.pos.x - r.x); }
    else if (kind < 3.5) { c = dither(at, in.pos.xy - r.xy); }
    else { c = hologram(at, size, t); }
    return from_srgb(clamp(c, vec4<f32>(0.0), vec4<f32>(1.0)));
}
