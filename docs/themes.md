# Theme shaders and effects

A theme file (`<config>/themes/<id>.toml`, or a built-in look in `resources/themes/`) sets
colours (`[colors]`), shape (`[style]`) and type (`[type]`). Two more tables let it draw anything
Rune can: a WGSL shader over a surface, and Rune's effects on a surface. `bloodtype theme show` prints
every surface, built-in shader (with its params) and effect at the end of the theme.

Code: `libs/kit/looks.blood` (the format and its checks), `libs/fx` (effects by name), `libs/wgsl`
(a theme's own shader, checked and turned into Metal), `app/looks.blood` (hands them to the window)
and `looks/host/` (draws them).

## Glass

A theme whose `background` is translucent gets Liquid Glass: macOS's own (`NSGlassEffectView`) or, on Linux, the
desktop's blur ([`docs/linux.md`](linux.md#liquid-glass)). The more translucent the `background`, the clearer the glass. A theme with
an opaque `background`, or a panel with a shadow of its own, stays solid. So does everything where there is no glass, when
Settings → Appearance → Liquid Glass is Off, or when it is System and macOS has Reduce Transparency on.

The action bar, the ⌘K menu, toasts and alerts are pieces of glass over the panel: they take `raised` as their tint, and a
lit edge in place of their border and shadow. Code: `libs/kit/glass.blood` and `app/themes.blood`.

## What the system asks for

Settings → Appearance → Accent Color, or `bloodtype theme accent theme|system`, puts the system's own accent in place of
the theme's, with the picked row and the focus ring where those are the accent. macOS, Plasma and GNOME have one.
Increase Contrast on macOS, or GNOME's High Contrast, makes quiet text louder and lines and fills more solid in every theme.
Reduce Motion and Reduce Transparency are followed too. On macOS a change shows at once, elsewhere at the next summon.
Code: `libs/os/calm.blood`, `libs/kit/wishes.blood`.

## Surfaces

`panel` (the launcher's whole panel), `settings` (the Settings window), `search` (the field's
band), `list` (the list or view under the field), `picked` (the picked row's highlight), `card`
(the calculator's answer) and `bar` (the action bar).

## `[shaders.<surface>]`

A WGSL fragment shader over a surface (Rune's `El::shader`): the surface draws into its own texture
and the shader decides each of its pixels. One shader per surface.

```toml
[shaders.panel]
builtin = "vhs"          # or file = "mine.wgsl" (beside the theme), or wgsl = '''...'''
clock = true             # redraw every frame, with u_rune.time in seconds
params = { noise = 0.12, tint = [1.0, 0.9, 0.9, 0.35], glow = "accent" }
```

Built in: `vhs`, `crt`, `dither`, `hologram` (`looks/shaders/`).

Writing one: `@fragment fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32>`. Rune's prelude
gives `in.uv` (0..1 over the surface), `in.pos` (pixels), `u_rune.size` (points), `u_rune.scale`,
`u_rune.time`, `rune_sample_srgb(uv)` (the surface's pixels as straight sRGB; transparent outside
0..1) and `rune_from_srgb(c)` (what to return). Each param is a function `p_<name>()`: a number is
`f32`, `[x, y]` a `vec2<f32>` (up to `vec4`), and a colour (`"#rrggbb"`, or a theme colour's name
like `"accent"`) a `vec4<f32>` in sRGB with straight alpha. A shader declares its params' defaults
in comments, `// @param noise = 0.1`, so a theme sets only what it changes. At most 64 numbers.

Blood Type checks the WGSL when the theme loads. A mistake shows under Settings →
Appearance, in `bloodtype theme`, on stderr, and as `theme change`'s answer; the surface then draws
without the shader.

## `[effects.<id>]`

One of Rune's effects (`rune-fx`) on a surface, drawn by Blood Type's compositor. Keys other than
these four are the effect's params, by their field names in `rune_fx` (`style` picks a variant):

```toml
[effects.screen]
fx = "crt"               # which effect
on = "panel"             # which surface (default panel)
place = "over"           # under or over the surface (each effect has a default)
scanline = 2.0           # params
roll = 1.0
```

Effects: `glow` (soft, neon, aura, mask), `pulse` (radar, breathe, heartbeat), `electric` (border,
charged), `fire` (top, border, heat, embers), `aurora`, `grain`, `shimmer`, `sparkles`, `crt`,
`chroma_split`, `heat_haze`, and `fill` with `style` one of rune-fx's fills (`liquid_metal`,
`mesh_gradient`, `dither`, `grain_gradient`, `fluted_glass`, `metaballs`, `swirl`, `voronoi`,
`waves`, `halftone`, `plastic`) and `preset`.

The launcher's window ends where its panel does, so light drawn outside the panel (a glow or fire
under it) doesn't show there: put those effects `over`, inside the panel. An effect inside a
surface with a shader goes through the shader too.

## Changing them

`bloodtype theme change` (and Quick AI's `theme_change`) takes paths:
`shaders.panel.params.noise 0.2`, `effects.screen.roll 0.5`, `effects.screen.off true`, or a whole
table, `{"set": {"effects.sparks": {"fx": "sparkles", "on": "picked"}}}`. Changes lay over the
theme's own, param by param, and `theme reset` takes them away.

## Cost

A theme without shaders or effects draws exactly as before: no compositor work and no extra
frames. A shader isolates its surface into a texture and runs once per pixel per frame. With
`clock = true`, or any effect, the launcher redraws every frame while it is open (never while it is
hidden).
