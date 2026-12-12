//! What an answer is doing while it comes in, as ONE line that shimmers (Ryan, Dec 10: a stack
//! of thinking and tool rows while streaming is janky), and its tool calls folded into one quiet
//! line once it's done. The shimmer is opencode-rune's (`session-view/src/working.rs`, Desktop's
//! `TextShimmer`): a soft-edged window of the label in a brighter ink slides over the label,
//! and the bright copy inside it slides back so it stays on the words.

use rune::tok::TextStyle;
use rune::{Color, Easing, El, LoopSpec, el, row, text};
use rycast_ai::chat::{Block, Reply, ToolState};
use rycast_ui::{Palette, type_};

use crate::machine::Run;

/// What a live answer is doing now, or `None` while the approval card asks instead.
pub fn doing(reply: &Reply, run: &Run) -> Option<String> {
    let running = reply.blocks.iter().rev().find_map(|b| match b {
        Block::Tool { name, state: ToolState::Running, .. } => Some(name.as_str()),
        _ => None,
    });
    match (run, running, reply.blocks.last()) {
        (Run::Approving { .. }, ..) => None,
        (Run::Queued { .. }, ..) => Some("Connecting to OpenCode".into()),
        (_, Some(tool), _) => Some(format!("Using {}", tool_title(tool))),
        (_, None, Some(Block::Text(_))) => Some("Writing".into()),
        (_, None, _) => Some("Thinking".into()),
    }
}

/// The live answer's status line.
pub fn line(key: String, words: &str, p: &Palette) -> El {
    row().key(key).h(20.0).center_y().child(shimmer(words, type_::LABEL(), p.tertiary_text, p.text))
}

/// A finished answer's tool calls, in one line where the first one ran.
pub fn tools(key: String, reply: &Reply, p: &Palette) -> El {
    let calls: Vec<(&str, ToolState)> = reply.blocks.iter().filter_map(|b| if let Block::Tool { name, state, .. } = b { Some((name.as_str(), *state)) } else { None }).collect();
    let failed = calls.iter().any(|(_, s)| *s == ToolState::Failed);
    let (mark, ink) = if failed { ("✕", p.danger) } else { ("✓", p.secondary_text) };
    let mut names: Vec<&str> = Vec::new();
    for (n, _) in &calls {
        if !names.contains(n) {
            names.push(n);
        }
    }
    let words = match names.iter().map(|n| n.strip_prefix("rycast_")).collect::<Option<Vec<_>>>() {
        // All Rycast's own: "Used Rycast: search, hotkeys list".
        Some(own) => format!("Used Rycast: {}", own.iter().map(|t| t.replace('_', " ")).collect::<Vec<_>>().join(", ")),
        None => format!("Used {}", names.iter().map(|n| tool_title(n)).collect::<Vec<_>>().join(", ")),
    };
    let badge = row().size(18.0, 18.0).center().radius(9.0).fill(p.control).child(text(mark).font(type_::CAP()).color(ink));
    row().key(key).gap(8.0).center_y().child(badge).child(text(words).font(type_::LABEL()).color(p.secondary_text).truncate())
}

/// A tool by its command for Rycast's own, else as OpenCode names it.
pub fn tool_title(name: &str) -> String {
    match name.strip_prefix("rycast_") {
        Some(tool) => format!("Rycast · {}", tool.replace('_', " ")),
        None => name.to_owned(),
    }
}

/// `words` in `weak` ink with a band of `strong` sweeping across, then a short rest out of
/// sight before the next pass.
fn shimmer(words: &str, font: TextStyle, weak: Color, strong: Color) -> El {
    let w = rune::text::measure(words, &[], font, None).0.max(1.0);
    let band = (w * 0.45).clamp(24.0, 90.0);
    let span = w + band;
    let pass = f64::from(span / 110.0);
    let period = pass + 0.5;
    let x0 = -band;
    let x1 = x0 + span * (period / pass) as f32;
    let slide = |a: f32, b: f32| LoopSpec::slide(period, [a, 0.0], [b, 0.0]).easing(Easing::LINEAR);
    let lit = el().key("lit").absolute(0.0, 0.0).w(band).h_full().looping(slide(-x0 / band, -x1 / band)).child(text(words.to_owned()).font(font).color(strong).absolute(0.0, 0.0));
    let sheen = el().key("sheen").absolute(0.0, 0.0).w(band).h_full().clip_fade(band / 2.5, 0.0, band / 2.5, 0.0).looping(slide(x0 / band, x1 / band)).child(lit);
    row().child(text(words.to_owned()).key("label").font(font).color(weak)).child(sheen)
}
