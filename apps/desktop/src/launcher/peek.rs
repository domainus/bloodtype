//! Quick Look (⌘Y): a preview of the picked row's file over the panel, as Raycast's
//! `quickLook` on a list item and Finder's space bar give. ↑/↓ move to the next row's file while
//! it shows; ⌘Y or Escape closes it; ↵ opens the row. Drawn by Rycast itself rather than the
//! macOS Quick Look panel (`QLPreviewPanel`), which would take focus from the launcher and close
//! it, and has no Linux counterpart.
//!
//! The file is read off the UI thread; [`Preview`] is what's showing.

use std::path::{Path, PathBuf};

use rune::{El, Tx, col, el, row, spacer, text};
use rycast_ui::widgets::{RowIcon, card, heading, icon};
use rycast_ui::{Palette, type_};

use super::{Event, Phase, view::dispatch};
use crate::App;
use crate::shell::core::{Msg, core};

/// The most of a text file read for its preview.
const TEXT_BYTES: usize = 32 * 1024;
/// The most text lines and folder entries drawn.
const LINES: usize = 40;

/// Quick Look's preview.
#[derive(Clone, Debug, Default)]
pub enum Preview {
    #[default]
    Closed,
    /// The picked row has no file to preview.
    Nothing,
    Loading { path: PathBuf },
    Ready { path: PathBuf, content: Content },
}

/// What a file holds, as far as a preview shows it.
#[derive(Clone, Debug)]
pub struct Content {
    pub facts: Vec<String>,
    pub body: Body,
}

#[derive(Clone, Debug)]
pub enum Body {
    /// The start of a text file; `more` when it goes on.
    Text { text: String, more: bool },
    /// A folder's entries (name, whether it is a folder), and how many more it has.
    Folder { entries: Vec<(String, bool)>, more: usize },
    /// Anything else: only its facts show.
    Binary,
    /// It couldn't be read.
    Failed(String),
}

/// ⌘Y, or Quick Look from the panel: opens the preview on a row with a file, or closes it.
pub fn toggle(s: &mut App, tx: &mut Tx) {
    match s.launcher.phase {
        Phase::Peek { .. } => dispatch(s, Event::TogglePeek, tx),
        Phase::Open { picked } if super::actions::preview_path(s, picked).is_some() => dispatch(s, Event::TogglePeek, tx),
        _ => crate::plugin_host::toast(s, "Nothing to preview".into()),
    }
}

/// Loads the picked row's file, unless it is the one showing.
pub fn load(s: &mut App) {
    let Phase::Peek { picked } = s.launcher.phase else { return };
    let Some(path) = super::actions::preview_path(s, picked) else {
        s.launcher.preview = Preview::Nothing;
        return;
    };
    let same = match &s.launcher.preview {
        Preview::Loading { path: p } | Preview::Ready { path: p, .. } => *p == path,
        Preview::Closed | Preview::Nothing => false,
    };
    if same {
        return;
    }
    s.launcher.preview = Preview::Loading { path: path.clone() };
    let inbox = core(s).inbox.clone();
    let spawned = rune::task::spawn("rycast-quick-look", move || {
        let content = read(&path);
        inbox.send(Msg::Preview(path, content));
    });
    if spawned.is_err() {
        s.launcher.preview = Preview::Nothing;
    }
}

/// A preview finished reading; kept only if its file is still the one wanted.
pub fn landed(s: &mut App, path: PathBuf, content: Content) {
    if matches!(&s.launcher.preview, Preview::Loading { path: p } if *p == path) {
        s.launcher.preview = Preview::Ready { path, content };
    }
}

pub fn close(s: &mut App) {
    s.launcher.preview = Preview::Closed;
}

fn read(path: &Path) -> Content {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) => return Content { facts: Vec::new(), body: Body::Failed(format!("can't read {}: {e}", path.display())) },
    };
    let mut facts = Vec::new();
    let body = if meta.is_dir() {
        match std::fs::read_dir(path) {
            Ok(rd) => {
                let mut entries: Vec<(String, bool)> = rd
                    .flatten()
                    .map(|e| (e.file_name().to_string_lossy().into_owned(), e.file_type().is_ok_and(|t| t.is_dir())))
                    .filter(|(n, _)| !n.starts_with('.'))
                    .collect();
                entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
                facts.push(format!("Folder · {} items", entries.len()));
                let more = entries.len().saturating_sub(LINES);
                entries.truncate(LINES);
                Body::Folder { entries, more }
            }
            Err(e) => Body::Failed(e.to_string()),
        }
    } else {
        facts.push(size(meta.len()));
        let mut buf = vec![0; TEXT_BYTES.min(meta.len() as usize)];
        let read = std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut buf));
        match read {
            Err(e) => Body::Failed(e.to_string()),
            // Text: no NUL bytes, and valid UTF-8 up to a character cut by the byte limit.
            Ok(()) if !buf.contains(&0) && std::str::from_utf8(&buf).map_or_else(|e| e.error_len().is_none(), |_| true) => {
                let text = String::from_utf8_lossy(&buf).into_owned();
                let lines: Vec<&str> = text.lines().collect();
                let more = (meta.len() as usize) > TEXT_BYTES || lines.len() > LINES;
                Body::Text { text: lines.into_iter().take(LINES).collect::<Vec<_>>().join("\n"), more }
            }
            Ok(()) => Body::Binary,
        }
    };
    if let Ok(modified) = meta.modified()
        && let Ok(ts) = jiff::Timestamp::try_from(modified)
    {
        facts.push(format!("Modified {}", ts.to_zoned(jiff::tz::TimeZone::system()).strftime("%-d %b %Y, %H:%M")));
    }
    Content { facts, body }
}

fn size(bytes: u64) -> String {
    let units = ["bytes", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u < units.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} bytes") } else { format!("{v:.1} {}", units[u]) }
}

/// The preview, in place of the rows.
pub fn view(s: &App, p: &Palette, area: El) -> El {
    let area = area.padding(14.0).gap(10.0);
    let (path, content) = match &s.launcher.preview {
        Preview::Ready { path, content } => (path, Some(content)),
        Preview::Loading { path } => (path, None),
        Preview::Closed | Preview::Nothing => {
            let tile = rune::el().size(56.0, 56.0).radius(16.0).fill(p.control.alpha(p.control.a * 0.6)).center().child(rune::text("📄").font(rycast_ui::type_::HERO));
            return area.child(rycast_ui::widgets::empty_state(Some(tile), "Nothing to Preview", Some("Quick Look shows files. Pick one and press ⌘Y."), p));
        }
    };
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    let c = core(s);
    let image = c.icons.get(path, &c.inbox);
    let glyph = if path.is_dir() { "📁" } else { "📄" };
    let lead = match &image {
        Some(img) => RowIcon::Image(img),
        None => RowIcon::Glyph(glyph),
    };
    let facts = content.map(|c| c.facts.join(" · ")).unwrap_or_default();
    let title = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(icon(lead, false, p))
        .child(col().gap(2.0).grow(1.0).min_w(0.0).child(text(name.as_str()).font(type_::TITLE).color(p.text).truncate()).child(
            text(format!("{} {facts}", parent(path))).font(type_::LABEL).color(p.secondary_text).truncate(),
        ));
    let area = area.child(title).child(el().h(1.0).w_full().fill(p.separator));
    let Some(content) = content else { return area.child(heading("Loading…", p)) };
    match &content.body {
        Body::Text { text: t, more } => {
            let mut block = card(p).grow(1.0).clip_rounded(10.0).child(text(t.as_str()).font(type_::LABEL.lh(17.0)).color(p.text).w_full().wrap());
            if *more {
                block = block.child(text("…").font(type_::LABEL).color(p.secondary_text));
            }
            area.child(block)
        }
        Body::Folder { entries, more } => {
            let mut list = card(p).grow(1.0).gap(4.0).clip_rounded(10.0);
            for (n, folder) in entries {
                list = list.child(row().gap(8.0).child(text(if *folder { "📁" } else { "📄" }).font(type_::LABEL)).child(text(n.as_str()).font(type_::LABEL).color(p.text).truncate()));
            }
            if *more > 0 {
                list = list.child(text(format!("and {more} more")).font(type_::LABEL).color(p.secondary_text));
            }
            area.child(list)
        }
        Body::Binary => area.child(col().w_full().grow(1.0).center().gap(8.0).child(text(glyph).font(type_::TITLE.lh(60.0))).child(text("No preview for this kind of file").font(type_::LABEL).color(p.secondary_text))).child(spacer()),
        Body::Failed(e) => area.child(text(e.as_str()).font(type_::LABEL).color(p.danger).w_full().wrap()),
    }
}

/// Where the file is, with `~` for home.
fn parent(path: &Path) -> String {
    let dir = path.parent().map(|d| d.display().to_string()).unwrap_or_default();
    match rycast_platform::Env::resolve().home.map(|h| h.display().to_string()) {
        Some(h) if dir.starts_with(&h) => format!("~{} ·", &dir[h.len()..]),
        _ => format!("{dir} ·"),
    }
}

