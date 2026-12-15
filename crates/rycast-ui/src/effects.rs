//! A theme's `[effects.<id>]` as Rune's effects (`rune-fx`): the effect by name, starting from
//! its defaults (or a style's), each parameter set by its field name in `rune_fx`'s params. Fills
//! go through `rune_fx::catalog`, which lists every fill style and its params already.

use rune_fx::{ParamKind, Value};
use rune_fx::{AuroraParams, DistortParams, ElectricParams, ElectricStyle, FireParams, FireStyle, Fx, GlowParams, GlowStyle, GrainParams, PulseParams, PulseStyle, Rgb, ShimmerParams, SparkleParams};

use crate::Palette;
use crate::looks::{EffectDef, Param, Place};

/// Sets a params struct's field named `k` from `v`: the float, colour and count fields listed.
macro_rules! set {
    ($g:ident, $k:ident, $v:ident, $p:ident; f32: $($f:ident),*; rgb: $($c:ident),*; u32: $($n:ident),*) => {
        match $k {
            $(stringify!($f) => $g.$f = number($k, $v)?,)*
            $(stringify!($c) => $g.$c = color($k, $v, $p)?,)*
            $(stringify!($n) => $g.$n = number($k, $v)?.max(0.0).round() as u32,)*
            _ => return Err(unknown($k, &[$(stringify!($f),)* $(stringify!($c),)* $(stringify!($n),)*].join(", "))),
        }
    };
}

/// The effects a theme can name, and what each is.
pub const NAMES: &[(&str, &str)] = &[
    ("glow", "light around the surface; style soft, neon, aura or mask"),
    ("pulse", "rings or a heartbeat around it; style radar, breathe or heartbeat"),
    ("electric", "arcs crawling along its edge; style border or charged"),
    ("fire", "flames; style top, border, heat or embers"),
    ("aurora", "drifting northern lights"),
    ("grain", "film grain"),
    ("shimmer", "a band of light sweeping across"),
    ("sparkles", "twinkling sparks"),
    ("crt", "a CRT: scanlines, bulge, colour fringes, vignette and a rolling band"),
    ("chroma_split", "colour channels pulled apart, with glitch slices"),
    ("heat_haze", "air shimmering over heat"),
    ("fill", "a procedural fill: `style` is one of rune-fx's fill styles (glass, dither, halftone, liquid metal…)"),
];

/// Builds `def`'s effect, and where it draws unless the theme says.
pub fn build(def: &EffectDef, p: &Palette) -> Result<(Fx, Place), String> {
    let name = def.fx.as_deref().ok_or_else(|| format!("name the effect: `fx = \"crt\"` ({})", names()))?;
    let style = def.params.get("style").map(|s| s.word().ok_or("`style` is a word")).transpose()?;
    let mut params: Vec<(&str, &Param)> = def.params.iter().filter(|(k, _)| k.as_str() != "style").map(|(k, v)| (k.as_str(), v)).collect();
    params.sort_by_key(|(k, _)| *k);
    let fx = match name {
        "glow" => {
            let mut g = GlowParams { style: pick(style, &[("soft", GlowStyle::Soft), ("neon", GlowStyle::Neon), ("aura", GlowStyle::Aura), ("mask", GlowStyle::Mask)])?.unwrap_or(GlowStyle::Soft), ..GlowParams::default() };
            for (k, v) in params {
                set!(g, k, v, p; f32: radius, intensity, inner, occlusion, breathe, breathe_period, heat, hot, aura_speed, rim_width, reach; rgb: color, core, third; u32:);
            }
            Fx::glow(g)
        }
        "pulse" => {
            let mut g = PulseParams { style: pick(style, &[("radar", PulseStyle::Radar), ("breathe", PulseStyle::Breathe), ("heartbeat", PulseStyle::Heartbeat)])?.unwrap_or(PulseStyle::Radar), ..PulseParams::default() };
            for (k, v) in params {
                set!(g, k, v, p; f32: period, reach, width, intensity, duration, repeat, lag, head_radius, occlusion; rgb: color, core; u32: count);
            }
            Fx::pulse(g)
        }
        "electric" => {
            let mut g = match pick(style, &[("border", ElectricStyle::Border), ("charged", ElectricStyle::Charged)])? {
                Some(ElectricStyle::Charged) => ElectricParams::charged(),
                _ => ElectricParams::default(),
            };
            for (k, v) in params {
                set!(g, k, v, p; f32: amplitude, frequency, speed, core_width, intensity, glow, forks, flicker, gap, fork_len, occlusion; rgb: color, core, cool; u32: strands);
            }
            Fx::electric(g)
        }
        "fire" => {
            let mut g = match pick(style, &[("top", FireStyle::Top), ("border", FireStyle::Border), ("heat", FireStyle::Heat), ("embers", FireStyle::Embers)])? {
                Some(FireStyle::Heat) => FireParams::heat(),
                Some(s) => FireParams { style: s, ..FireParams::default() },
                None => FireParams::default(),
            };
            for (k, v) in params {
                set!(g, k, v, p; f32: height, scale, speed, intensity, ember_rise, ember_size, ember_life, warp, sides, base_glow, occlusion, swirl, smoke; rgb: low, mid, hot; u32: embers);
            }
            Fx::fire(g)
        }
        "aurora" => {
            let mut g = AuroraParams::default();
            no_style(style)?;
            for (k, v) in params {
                set!(g, k, v, p; f32: scale, speed, intensity, feather; rgb: a, b, c; u32:);
            }
            Fx::aurora(g)
        }
        "grain" => {
            let mut g = GrainParams::default();
            no_style(style)?;
            for (k, v) in params {
                set!(g, k, v, p; f32: amount, fps, feather; rgb:; u32:);
            }
            Fx::grain(g)
        }
        "shimmer" => {
            let mut g = ShimmerParams::default();
            no_style(style)?;
            for (k, v) in params {
                if k == "use_mask" {
                    g.use_mask = v.number().ok_or("`use_mask` is true or false")? != 0.0;
                    continue;
                }
                set!(g, k, v, p; f32: base_alpha, period, band, angle, intensity, pause, feather; rgb: color, base; u32:);
            }
            Fx::shimmer(g)
        }
        "sparkles" => {
            let mut g = SparkleParams::default();
            no_style(style)?;
            for (k, v) in params {
                set!(g, k, v, p; f32: life, size, intensity, margin; rgb: color; u32: count);
            }
            Fx::sparkles(g)
        }
        "crt" => {
            no_style(style)?;
            let DistortParams::Crt { mut bulge, mut scanline, mut scan_depth, mut chroma, mut vignette, mut glow, mut roll, mut feather } = DistortParams::crt() else { unreachable!() };
            for (k, v) in params {
                let n = number(k, v)?;
                match k {
                    "bulge" => bulge = n,
                    "scanline" => scanline = n,
                    "scan_depth" => scan_depth = n,
                    "chroma" => chroma = n,
                    "vignette" => vignette = n,
                    "glow" => glow = n,
                    "roll" => roll = n,
                    "feather" => feather = n,
                    _ => return Err(unknown(k, "bulge, scanline, scan_depth, chroma, vignette, glow, roll, feather")),
                }
            }
            Fx::distort(DistortParams::Crt { bulge, scanline, scan_depth, chroma, vignette, glow, roll, feather })
        }
        "chroma_split" => {
            no_style(style)?;
            let (mut offset, mut glitch, mut feather) = ([2.0, 0.0], 0.0, 2.0);
            for (k, v) in params {
                match k {
                    "offset" => offset = vec2(k, v)?,
                    "glitch" => glitch = number(k, v)?,
                    "feather" => feather = number(k, v)?,
                    _ => return Err(unknown(k, "offset, glitch, feather")),
                }
            }
            Fx::distort(DistortParams::ChromaSplit { offset, glitch, feather })
        }
        "heat_haze" => {
            no_style(style)?;
            let (mut height, mut scale, mut speed, mut amount, mut whole_shape) = (60.0, 18.0, 1.2, 3.0, true);
            for (k, v) in params {
                match k {
                    "height" => height = number(k, v)?,
                    "scale" => scale = number(k, v)?,
                    "speed" => speed = number(k, v)?,
                    "amount" => amount = number(k, v)?,
                    "whole_shape" => whole_shape = number(k, v)? != 0.0,
                    _ => return Err(unknown(k, "height, scale, speed, amount, whole_shape")),
                }
            }
            Fx::distort(DistortParams::HeatHaze { height, scale, speed, amount, whole_shape })
        }
        "fill" => fill(style, &params, p)?,
        _ => return Err(format!("no effect `{name}` ({})", names())),
    };
    let place = match fx.clone().on(rune_fx::Shape::rounded(0.0, 0.0, 1.0, 1.0, 0.0)).place {
        rune_fx::Place::Under => Place::Under,
        rune_fx::Place::Over => Place::Over,
    };
    Ok((fx, place))
}


fn fill(style: Option<&str>, params: &[(&str, &Param)], p: &Palette) -> Result<Fx, String> {
    let styles = || rune_fx::fill_styles().iter().map(|s| s.id).collect::<Vec<_>>().join(", ");
    let style = style.ok_or_else(|| format!("a fill needs a `style` ({})", styles()))?;
    let info = rune_fx::fill_style(style).ok_or_else(|| format!("no fill style `{style}` ({})", styles()))?;
    let mut fill = match params.iter().find(|(k, _)| *k == "preset") {
        Some((_, v)) => {
            let id = v.word().ok_or("`preset` is a word")?;
            info.preset(id).ok_or_else(|| format!("no {style} preset `{id}` ({})", info.presets.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?.fill()
        }
        None => info.default_fill(),
    };
    for &(k, v) in params.iter().filter(|(k, _)| *k != "preset") {
        let Some(param) = info.params.iter().find(|q| q.id == k) else {
            return Err(unknown(k, &info.params.iter().map(|q| q.id).collect::<Vec<_>>().join(", ")));
        };
        let value = match param.kind {
            ParamKind::Number { .. } => Value::Number(number(k, v)?),
            ParamKind::Count { .. } => Value::Count(number(k, v)?.max(0.0).round() as u32),
            ParamKind::Toggle => Value::Toggle(number(k, v)? != 0.0),
            ParamKind::Choice(choices) => {
                let w = v.word().ok_or_else(|| format!("`{k}` is one of {}", choices.iter().map(|c| c.id).collect::<Vec<_>>().join(", ")))?;
                Value::Choice(choices.iter().position(|c| c.id == w).ok_or_else(|| format!("`{k}` is one of {}", choices.iter().map(|c| c.id).collect::<Vec<_>>().join(", ")))?)
            }
            ParamKind::Color => Value::Color(color(k, v, p)?),
            ParamKind::Point => Value::Point(vec2(k, v)?),
            _ => return Err(format!("`{k}` can't be set from a theme yet")),
        };
        if !fill.set(k, value) {
            return Err(format!("`{k}` didn't take that value"));
        }
    }
    Ok(Fx::fill(fill))
}

fn pick<T: Copy>(style: Option<&str>, styles: &[(&str, T)]) -> Result<Option<T>, String> {
    match style {
        None => Ok(None),
        Some(s) => styles.iter().find(|(n, _)| *n == s).map(|(_, t)| Some(*t)).ok_or_else(|| format!("no style `{s}` ({})", styles.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "))),
    }
}

fn no_style(style: Option<&str>) -> Result<(), String> {
    match style {
        Some(_) => Err("this effect has no styles".to_owned()),
        None => Ok(()),
    }
}

fn number(k: &str, v: &Param) -> Result<f32, String> {
    v.number().ok_or_else(|| format!("`{k}` is a number"))
}

fn vec2(k: &str, v: &Param) -> Result<[f32; 2], String> {
    match v {
        Param::Vector(xs) if xs.len() == 2 => Ok([xs[0] as f32, xs[1] as f32]),
        _ => Err(format!("`{k}` is two numbers, [x, y]")),
    }
}

fn color(k: &str, v: &Param, p: &Palette) -> Result<Rgb, String> {
    v.color(p).map(|c| Rgb([c.r, c.g, c.b])).ok_or_else(|| format!("`{k}` is a colour: `#rrggbb` or a theme colour's name"))
}

fn unknown(k: &str, known: &str) -> String {
    format!("no parameter `{k}` (it has {known})")
}

fn names() -> String {
    NAMES.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
}
