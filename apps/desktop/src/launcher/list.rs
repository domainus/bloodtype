//! Drawing a list or grid: rows (or cells) under their section headings, each row's accessories
//! and tooltips, the empty view, and the search bar dropdown's choices (⌘P). Rows scroll by
//! whole lines so the pick stays in view.

use rune::{El, Image, Tx, col, el, row, text};
use rycast_catalog::Icon;
use rycast_ui::widgets::{RowIcon, accessory_text, answer_card, empty_state, heading, keycap, keycap_highlighted, kind, result_row, section_heading, tag};
use rycast_ui::{Palette, metrics, type_};

use super::items::{self, Group, Row, Target};
use super::views::{Accessory, AccessoryContent, Dropdown, Frame, ViewData};
use super::{Event, actions};
use crate::App;
use crate::shell::core::core;

/// One line of a list: a section's heading, root search's group heading, or row `n` of the
/// rows showing.
#[derive(Clone, Copy)]
enum Line {
    Heading(usize),
    Group(Group),
    Row(usize),
}

impl Line {
    fn height(self, rows: &[Row]) -> f32 {
        match self {
            Line::Heading(_) | Line::Group(_) => HEADING_LINE,
            Line::Row(n) if matches!(rows[n].target, Target::Answer(_)) => metrics::CARD_H,
            Line::Row(_) => ROW_LINE,
        }
    }
}

/// The lines to draw from `lines` (each `heights[i]` tall) so line `focus` shows within `budget`,
/// scrolled no further than needed and never past the end.
pub(super) fn window(heights: &[f32], focus: usize, budget: f32) -> std::ops::Range<usize> {
    let fits = |from: usize, to: usize| heights[from..to].iter().sum::<f32>() <= budget;
    let focus = focus.min(heights.len().saturating_sub(1));
    let mut start = 0;
    while start < focus && !fits(start, focus + 1) {
        start += 1;
    }
    // Don't leave room below the last line: pull the window back up.
    while start > 0 && fits(start - 1, heights.len()) {
        start -= 1;
    }
    let mut end = start;
    while end < heights.len() && fits(start, end + 1) {
        end += 1;
    }
    start..end.max(focus + 1).min(heights.len())
}

const ROW_LINE: f32 = metrics::ROW_H;
const HEADING_LINE: f32 = metrics::SECTION_H;

/// The section heading text for section `n` of the top view, when it has a title.
fn titled(data: &ViewData, n: usize) -> Option<(&str, Option<&str>)> {
    let sec = data.sections.get(n)?;
    sec.title.as_deref().map(|t| (t, sec.subtitle.as_deref()))
}

/// The lines of `rows`: headings wherever the section (or root search's group) changes.
fn lines(rows: &[Row], data: Option<&ViewData>) -> Vec<Line> {
    let mut out = Vec::with_capacity(rows.len() + 4);
    let mut last = None;
    let mut group = None;
    for (n, r) in rows.iter().enumerate() {
        if let Some((g, _)) = r.root {
            if group != Some(g) {
                out.push(Line::Group(g));
            }
            group = Some(g);
        }
        if let (Some(d), Target::ViewItem(i)) = (data, &r.target) {
            let sec = d.items.get(*i).map_or(0, |it| it.section);
            if last != Some(sec) && titled(d, sec).is_some() {
                out.push(Line::Heading(sec));
            }
            last = Some(sec);
        }
        out.push(Line::Row(n));
    }
    out
}

/// The icon for a row: app icons load off-thread and appear when they land.
fn row_image(s: &App, icon: &Icon) -> Option<Image> {
    match icon {
        Icon::File(path) => {
            let c = core(s);
            c.icons.get(path, &c.inbox)
        }
        _ => None,
    }
}

fn lead<'a>(s: &App, icon: &'a Icon, image: Option<&'a Image>, selected: bool, p: &Palette) -> RowIcon<'a> {
    match (icon, image) {
        (_, Some(img)) => RowIcon::Image(img),
        (Icon::Glyph(g), None) => RowIcon::Glyph(g),
        (Icon::Image(_), None) => RowIcon::Drawn(crate::images::icon(s, icon, metrics::ICON, selected, p)),
        _ => RowIcon::None,
    }
}

/// The lines that show with line `focus` in view: enough to keep the pick above the action
/// bar, then more under it, where they fade out.
fn shown(heights: &[f32], focus: usize) -> std::ops::Range<usize> {
    let body = metrics::BODY_H - 2.0 * metrics::LIST_INSET;
    let r = window(heights, focus, body - metrics::FOOT_H);
    let mut end = r.end;
    while end < heights.len() && heights[r.start..=end].iter().sum::<f32>() <= body + ROW_LINE {
        end += 1;
    }
    r.start..end
}

/// The rows (root results, or a list view's): headings, rows, accessories, the empty view.
pub fn list(s: &App, rows: &[Row], picked: usize, p: &Palette, mut area: El) -> El {
    let data = s.launcher.stack.last().and_then(Frame::data);
    if rows.is_empty() {
        return empty(s, data, p, area);
    }
    let lines = lines(rows, data);
    let heights: Vec<f32> = lines.iter().map(|l| l.height(rows)).collect();
    let focus = lines.iter().position(|l| matches!(l, Line::Row(n) if *n == picked)).unwrap_or(0);
    for line in &lines[shown(&heights, focus)] {
        let i = match *line {
            Line::Heading(sec) => {
                if let Some((t, sub)) = data.and_then(|d| titled(d, sec)) {
                    area = area.child(section_heading(t, sub, p));
                }
                continue;
            }
            Line::Group(g) => {
                area = area.child(heading(&g.heading(&s.launcher.query.text), p));
                continue;
            }
            Line::Row(i) => i,
        };
        let r = &rows[i];
        let selected = i == picked;
        let run = move |s: &mut App, tx: &mut Tx| {
            if let Some(r) = items::rows(s).into_iter().nth(i) {
                actions::run_row(s, &r, tx);
            }
        };
        // The calculator's answer is a card, as Raycast draws it.
        if let Target::Answer(a) = &r.target {
            let question = s.launcher.query.text.trim();
            // Under the answer, what ↵ copies when it differs from what shows.
            let copied = (a.copy != a.text).then_some(a.copy.as_str());
            area = area.child(answer_card(question, &a.text, (Some(&a.note), copied), selected, p).on_press_tx(run));
            continue;
        }
        let image = row_image(s, &r.icon);
        // An app whose icon hasn't landed (or has none) shows its initial.
        let initial = r.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        let icon = match (&r.icon, image.as_ref()) {
            (Icon::File(_), None) => RowIcon::Glyph(&initial),
            (icon, image) => lead(s, icon, image, selected, p),
        };
        let item = match (&r.target, data) {
            (Target::ViewItem(n), Some(d)) => d.items.get(*n),
            _ => None,
        };
        // A view row's accessories take the badge's place.
        let badge = if item.is_some() { None } else { r.badge.as_deref() };
        let mut line = result_row(format!("result-{i}"), icon, &r.title, &r.detail, badge, selected, p);
        if let Some(it) = item {
            for (k, a) in it.accessories.iter().enumerate() {
                line = line.child(accessory(s, a, selected, p).key(format!("acc-{i}-{k}")));
            }
            if let Some(t) = &it.tooltip {
                line = line.help(t.as_str());
            }
        }
        if let Some((_, k)) = r.root {
            line = line.child(kind(k.label(), p));
        }
        area = area.child(line.on_press_tx(run));
    }
    area
}

/// What shows with no rows: nothing while the plugin is loading, its empty view, or a word.
fn empty(s: &App, data: Option<&ViewData>, p: &Palette, area: El) -> El {
    match data {
        Some(d) if d.loading => area,
        Some(ViewData { empty: Some(e), .. }) => {
            let icon = (e.icon != Icon::None).then(|| crate::images::icon(s, &e.icon, 48.0, false, p));
            area.child(empty_state(icon, e.title.as_deref().unwrap_or("No Results"), e.description.as_deref(), p))
        }
        _ => area.child(heading(if s.launcher.query.text.trim().is_empty() { "Nothing here yet" } else { "No results" }, p)),
    }
}

/// One accessory: an icon, then its text, date or tag.
fn accessory(s: &App, a: &Accessory, selected: bool, p: &Palette) -> El {
    let tint = a.color.as_ref().map(|c| crate::images::color(c, p));
    let mut r = row().gap(4.0).center_y();
    if a.icon != Icon::None {
        r = r.child(crate::images::icon(s, &a.icon, 16.0, selected, p));
    }
    r = match &a.content {
        AccessoryContent::None => r,
        AccessoryContent::Text(t) => r.child(accessory_text(t, tint, selected, p)),
        AccessoryContent::Date(ms) => r.child(accessory_text(&ago(*ms, rycast_platform::wall_ms() as f64), tint, selected, p)),
        AccessoryContent::Tag(t) => r.child(tag(t, tint, selected, p)),
    };
    match &a.tooltip {
        Some(t) => r.help(t.as_str()),
        None => r,
    }
}

/// `at` (ms since 1970) relative to `now`, as Raycast's date accessories read: "now", "5m",
/// "3h", "2d", then "Mar 4".
pub fn ago(at: f64, now: f64) -> String {
    let secs = (now - at) / 1000.0;
    let (future, secs) = (secs < 0.0, secs.abs());
    let short = match secs {
        s if s < 60.0 => return "now".into(),
        s if s < 3600.0 => format!("{}m", (s / 60.0) as i64),
        s if s < 86_400.0 => format!("{}h", (s / 3600.0) as i64),
        s if s < 7.0 * 86_400.0 => format!("{}d", (s / 86_400.0) as i64),
        _ => return month_day(at),
    };
    if future { format!("in {short}") } else { short }
}

/// "Mar 4" for a time in ms since 1970 (UTC), by Howard Hinnant's days-to-civil.
fn month_day(ms: f64) -> String {
    let days = (ms / 86_400_000.0).floor() as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {day}", MONTHS[(month - 1) as usize])
}

/// A list whose rows carry `detail`: the rows on the left, the picked row's detail on the right
/// (clipboard history, snippets).
pub fn split(s: &App, data: &ViewData, picked: usize, p: &Palette, area: El) -> El {
    let rows = items::rows(s);
    let left = list(s, &rows, picked, p, col().key("rows").w(300.0).h_full().padding(6.0));
    let item = match rows.get(picked).map(|r| &r.target) {
        Some(Target::ViewItem(i)) => data.items.get(*i),
        _ => None,
    };
    let mut right = super::view::markdown(s, item.and_then(|it| it.detail.as_deref()).unwrap_or_default(), p, col().w_full().min_w(0.0).padding(14.0).gap(8.0));
    // The row's metadata under its markdown, as Raycast's `List.Item.Detail.Metadata`.
    if let Some(it) = item.filter(|it| !it.metadata.is_empty()) {
        right = super::metadata::panel(s, &it.metadata, p, right.child(el().h(1.0).w_full().fill(p.separator)));
    }
    // ↑/↓ move between rows here, so a long detail scrolls by wheel or trackpad.
    let right = super::view::scroller("detail").w(metrics::PANEL.0 - 301.0).h_full().child(right);
    area.padding(0.0).gap(0.0).child(row().w_full().grow(1.0).child(left).child(el().w(1.0).h_full().fill(p.separator)).child(right))
}

/// The lines of a grid shown at once.
const GRID_ROWS: usize = 4;

/// One line of a grid: a heading, or the cells at these row indices.
enum GridLine {
    Heading(usize),
    Cells(Vec<usize>),
}

pub fn grid(s: &App, cols: usize, picked: usize, p: &Palette, mut area: El) -> El {
    let rows = items::rows(s);
    let data = s.launcher.stack.last().and_then(Frame::data);
    if rows.is_empty() {
        return empty(s, data, p, area);
    }
    // Each section's cells start a new line under its heading.
    let mut lines: Vec<GridLine> = Vec::new();
    let mut last = None;
    for (n, r) in rows.iter().enumerate() {
        let sec = match (&r.target, data) {
            (Target::ViewItem(i), Some(d)) => d.items.get(*i).map_or(0, |it| it.section),
            _ => 0,
        };
        if last != Some(sec) {
            if let Some(d) = data
                && titled(d, sec).is_some()
            {
                lines.push(GridLine::Heading(sec));
            }
            lines.push(GridLine::Cells(Vec::new()));
            last = Some(sec);
        }
        match lines.last_mut() {
            Some(GridLine::Cells(c)) if c.len() < cols => c.push(n),
            _ => lines.push(GridLine::Cells(vec![n])),
        }
    }
    // Equal cells across the panel; narrow ones show only the glyph (the footer names the pick).
    let gap = 6.0;
    let cell_w = (metrics::PANEL.0 - 2.0 * metrics::LIST_INSET - gap * (cols - 1) as f32) / cols as f32;
    let titled_cells = cols <= 5;
    let cell_h = if titled_cells { 84.0 } else { 76.0 };
    let heights: Vec<f32> = lines.iter().map(|l| if let GridLine::Heading(_) = l { HEADING_LINE } else { cell_h + 2.0 }).collect();
    let focus = lines.iter().position(|l| matches!(l, GridLine::Cells(c) if c.contains(&picked))).unwrap_or(0);
    let glyph_style = rune::tok::TextStyle { size: if titled_cells { 30.0 } else { 34.0 }, ..type_::BODY }.lh(42.0);
    for line in &lines[window(&heights, focus, GRID_ROWS as f32 * (cell_h + 2.0))] {
        let cells = match line {
            GridLine::Heading(sec) => {
                if let Some((t, sub)) = data.and_then(|d| titled(d, *sec)) {
                    area = area.child(section_heading(t, sub, p));
                }
                continue;
            }
            GridLine::Cells(c) => c,
        };
        let mut strip = row().w_full().gap(gap);
        for &i in cells {
            let item = &rows[i];
            let selected = i == picked;
            let (fill, ink) = if selected { (p.selection, p.selection_text) } else { (p.control, p.text) };
            let glyph = match &item.icon {
                Icon::Glyph(g) => g.as_str(),
                _ => "",
            };
            let mut cell = col()
                .key(format!("cell-{i}"))
                .w(cell_w)
                .h(cell_h)
                .radius(10.0)
                .fill(fill)
                .center()
                .gap(4.0)
                .clip_rounded(10.0)
                .child(text(glyph).font(glyph_style).color(ink));
            if titled_cells {
                cell = cell.child(text(item.title.as_str()).font(type_::LABEL).color(ink).truncate().px(6.0));
            }
            let tip = match (&item.target, data) {
                (Target::ViewItem(n), Some(d)) => d.items.get(*n).and_then(|it| it.tooltip.as_deref()),
                _ => None,
            };
            if let Some(t) = tip {
                cell = cell.help(t);
            }
            strip = strip.child(cell.on_press_tx(move |s: &mut App, tx: &mut Tx| {
                if let Some(r) = items::rows(s).into_iter().nth(i) {
                    actions::run_row(s, &r, tx);
                }
            }));
        }
        area = area.child(strip);
    }
    area
}

/// The search bar's dropdown trigger: the picked choice's title and a chevron.
pub fn dropdown_button(d: &Dropdown, filter: Option<&str>, open: bool, p: &Palette) -> El {
    let label = format!("{} ▾", d.title_of(filter).unwrap_or("All"));
    let cap = if open { keycap_highlighted(&label, p) } else { keycap(&label, p) };
    // A click keeps the search field focused: it owns the arrows and ↵ that drive the open
    // dropdown, so taking focus here left them dead.
    let cap = cap.key("dropdown").preserve_focus_on_press(true).on_press_tx(|s: &mut App, tx: &mut Tx| {
        toggle_dropdown(s, tx);
    });
    match &d.tooltip {
        Some(t) => cap.help(t.as_str()),
        None => cap,
    }
}

/// ⌘P: opens (or closes) the top view's dropdown, its current choice picked.
pub fn toggle_dropdown(s: &mut App, tx: &mut Tx) -> bool {
    let Some(frame) = s.launcher.stack.last() else { return false };
    let Some(d) = frame.data().and_then(|d| d.dropdown.as_ref()) else { return false };
    let current = d.options.iter().position(|o| Some(&o.value) == frame.live.filter.as_ref()).unwrap_or(0);
    let count = d.options.len();
    super::view::dispatch(s, Event::ToggleDropdown { count, current }, tx);
    true
}

/// The open dropdown's choices, grouped under their headings; the current one is marked.
pub fn dropdown_panel(s: &App, picked: usize, p: &Palette, mut area: El) -> El {
    let Some(frame) = s.launcher.stack.last() else { return area };
    let Some(d) = frame.data().and_then(|d| d.dropdown.as_ref()) else { return area };
    area = area.child(heading(d.tooltip.as_deref().unwrap_or("Filter"), p));
    let mut lines = Vec::new();
    let mut last = None;
    for (n, o) in d.options.iter().enumerate() {
        if last != Some(o.section) && d.sections.get(o.section).is_some_and(|s| s.title.is_some()) {
            lines.push(Line::Heading(o.section));
        }
        last = Some(o.section);
        lines.push(Line::Row(n));
    }
    let heights: Vec<f32> = lines.iter().map(|l| if let Line::Heading(_) = l { HEADING_LINE } else { ROW_LINE }).collect();
    let focus = lines.iter().position(|l| matches!(l, Line::Row(n) if *n == picked)).unwrap_or(0);
    for line in &lines[window(&heights, focus, metrics::BODY_H - metrics::FOOT_H - 2.0 * metrics::LIST_INSET - HEADING_LINE)] {
        let n = match *line {
            Line::Heading(sec) => {
                if let Some(t) = d.sections.get(sec).and_then(|s| s.title.as_deref()) {
                    area = area.child(section_heading(t, None, p));
                }
                continue;
            }
            Line::Group(_) => continue,
            Line::Row(n) => n,
        };
        let o = &d.options[n];
        let icon = match &o.icon {
            Icon::None => RowIcon::None,
            Icon::Glyph(g) => RowIcon::Glyph(g),
            other => RowIcon::Drawn(crate::images::icon(s, other, metrics::ICON, n == picked, p)),
        };
        let current = Some(&o.value) == frame.live.filter.as_ref();
        area = area.child(result_row(format!("choice-{n}"), icon, &o.title, "", current.then_some("✓"), n == picked, p).on_press_tx(
            move |s: &mut App, tx: &mut Tx| {
                let count = s.launcher.stack.last().and_then(Frame::data).and_then(|d| d.dropdown.as_ref()).map_or(0, |d| d.options.len());
                super::view::dispatch(s, Event::Pick { index: n, count }, tx);
                super::view::dispatch(s, Event::Submit { count }, tx);
            },
        ));
    }
    area
}
