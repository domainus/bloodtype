//! Drawing a list or grid: rows (or cells) under their section headings, each row's accessories
//! and tooltips, the empty view, and the search bar dropdown's choices (⌘P). Each scrolls by
//! wheel or trackpad in a viewport that builds only the lines in view (`scroll`).

use rune::{El, Image, Span, Tx, col, el, rich, row, spacer, text};
use rycast_catalog::Icon;
use rycast_ui::widgets::{RowIcon, icon as row_icon, pick_slot, quiet_on, accessory_text, answer_card, chevron, empty_state, heading, kind_on, popover, popover_heading, popover_rule, result_row, section_heading, tag};
use rycast_ui::{Palette, metrics, type_};

use super::items::{self, Group, Row, Target};
use super::views::{Accessory, AccessoryContent, Dropdown, Frame, ListHeader, ViewData};
use super::{Event, actions, scroll};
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
            Line::Heading(_) | Line::Group(_) => heading_line(),
            Line::Row(n) if matches!(rows[n].target, Target::Answer(_)) => metrics::card_height(),
            Line::Row(_) => row_line(),
        }
    }
}

fn row_line() -> f32 {
    metrics::row_height()
}
fn heading_line() -> f32 {
    metrics::section_height()
}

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
        (Icon::Image(_), None) => RowIcon::Drawn(crate::images::icon(s, icon, metrics::icon_size(), selected, p)),
        _ => RowIcon::None,
    }
}

/// The viewport a list's rows scroll in: one per stack depth, so a pushed view opens at its top.
pub fn key(s: &App) -> String {
    format!("list-{}", s.launcher.stack.len())
}

/// `rows` laid out under their headings, with row `picked` the pick.
fn layout(s: &App, rows: &[Row], picked: usize) -> (Vec<Line>, scroll::Lines) {
    let data = s.launcher.stack.last().and_then(Frame::data);
    let lines = lines(rows, data);
    let heights: Vec<f32> = lines.iter().map(|l| l.height(rows)).collect();
    let keys = lines
        .iter()
        .enumerate()
        .map(|(n, l)| match l {
            Line::Row(i) => format!("result-{i}"),
            Line::Heading(_) | Line::Group(_) => format!("heading-{n}"),
        })
        .collect();
    let focus = lines.iter().position(|l| matches!(l, Line::Row(n) if *n == picked)).unwrap_or(0);
    let lead = scroll::lead(focus, |n| !matches!(lines[n], Line::Row(_)));
    // A list that runs under the action bar keeps its pick above it.
    let cover = if super::view::scrolls_under_bar(s) { metrics::foot_height() } else { 0.0 };
    let height = metrics::body_height() - 2.0 - (metrics::foot_height() - cover) - header(s).map_or(0.0, |_| HEADER_HEIGHT);
    let lines_ = scroll::Lines::new(key(s), keys, heights, focus, lead).cover(cover).height(height);
    (lines, lines_)
}

/// The rows' lines, for `scroll::reveal`.
pub(super) fn laid(s: &App, rows: &[Row], picked: usize) -> scroll::Lines {
    layout(s, rows, picked).1
}

/// The rows (root results, or a list view's): headings, rows, accessories, the empty view.
/// They scroll by wheel or trackpad; the keys move the pick and `scroll::reveal` follows it.
pub fn list(s: &App, rows: &[Row], picked: usize, p: &Palette, area: El) -> El {
    let data = s.launcher.stack.last().and_then(Frame::data);
    if rows.is_empty() {
        return empty(s, data, p, area);
    }
    let (lines, laid) = layout(s, rows, picked);
    let (rows, p) = (rows.to_vec(), *p);
    let rows_view = scroll::viewport(s, &laid, move |s: &App, n| line(s, lines[n], &rows, picked, &p)).grow(1.0);
    // Scrolled within a few rows of the end, a paged view loads its next page.
    let rows_view = rows_view.on_scroll_tail_gap_if(3.0 * row_line(), |s: &mut App, far| !far && crate::plugin_host::live::load_more(s));
    let area = match header(s) {
        Some(h) => area.child(header_block(h, &p)),
        None => area,
    };
    area.child(rows_view)
}

/// One line of a list: a heading or a row.
fn line(s: &App, line: Line, rows: &[Row], picked: usize, p: &Palette) -> El {
    let data = s.launcher.stack.last().and_then(Frame::data);
    let i = match line {
        Line::Heading(sec) => {
            return match data.and_then(|d| titled(d, sec)) {
                Some((t, sub)) => section_heading(t, sub, p),
                None => el(),
            };
        }
        Line::Group(g) => return heading(&g.heading(&s.launcher.query.text), p),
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
        return answer_card(question, &a.text, (a.note.as_deref(), copied), selected, p).on_press_tx(run);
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
    let mut line = match item.and_then(|it| it.lead.as_deref()) {
        Some(lead) => lead_row(format!("result-{i}"), icon, lead, &r.title, selected, p),
        None => result_row(format!("result-{i}"), icon, &r.title, &r.detail, badge, selected, p),
    };
    if let Some(it) = item {
        for (k, a) in it.accessories.iter().enumerate() {
            line = line.child(accessory(s, a, selected, p).key(format!("acc-{i}-{k}")));
        }
        if let Some(t) = &it.tooltip {
            line = line.help(t.as_str());
        }
        // Something over fades, unless it is the pick.
        if it.dimmed && !selected {
            line = line.dim(0.5);
        }
    }
    // Holding ⌘ shows the chord that runs the row where its kind sits.
    match (super::quick::number(s, i), r.root) {
        // Both sides fade, so letting go of ⌘ crossfades back as holding it did.
        (Some(n), _) => line = line.child(rycast_ui::motion::veil(rycast_ui::widgets::keys(&format!("⌘{n}"), p).key(format!("digit-{i}")))),
        (None, Some((_, k))) => line = line.child(rycast_ui::motion::veil(kind_on(k.label(), selected, p).key(format!("kind-{i}")))),
        (None, None) => {}
    }
    line.on_press_tx(run)
}

/// What shows with no rows: nothing while the plugin is loading, its empty view, or a word.
fn empty(s: &App, data: Option<&ViewData>, p: &Palette, area: El) -> El {
    match data {
        Some(d) if d.loading => area,
        Some(ViewData { empty: Some(e), .. }) => {
            // A glyph sits on the same soft tile as the built-in empty states; a picture is its own.
            let icon = match &e.icon {
                Icon::None => None,
                Icon::Glyph(g) if g == rycast_ui::widgets::SPARKLE_GLYPH => Some(rycast_ui::widgets::empty_tile(rycast_ui::widgets::sparkle(28.0, p), p)),
                Icon::Glyph(g) => Some(rycast_ui::widgets::empty_tile(rune::text(g.as_str()).font(rycast_ui::type_::hero()), p)),
                // A plain symbol sits on the tile too, like a glyph.
                Icon::Image(img) if matches!(img.source, rycast_catalog::Source::Symbol(_)) && img.tint.is_none() => Some(rycast_ui::widgets::empty_tile(crate::images::icon(s, &e.icon, 28.0, false, p), p)),
                other => Some(crate::images::icon(s, other, 48.0, false, p)),
            };
            area.child(empty_state(icon, e.title.as_deref().unwrap_or("No Results"), e.description.as_deref(), p))
        }
        _ => area.child(rycast_ui::widgets::no_results(&s.launcher.query.text, p)),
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
        AccessoryContent::Keys(k) => r.child(rycast_ui::widgets::shortcut(k, p)),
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

/// One line of a grid: a heading, or the cells at these row indices.
pub(super) enum GridLine {
    Heading(usize),
    Cells(Vec<usize>),
}

/// A grid's lines: each section's cells start a new line under its heading.
pub(super) fn grid_lines(rows: &[Row], data: Option<&ViewData>, cols: usize) -> Vec<GridLine> {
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
            lines.push(GridLine::Cells(vec![n]));
            last = Some(sec);
            continue;
        }
        match lines.last_mut() {
            Some(GridLine::Cells(c)) if c.len() < cols => c.push(n),
            _ => lines.push(GridLine::Cells(vec![n])),
        }
    }
    lines
}

/// Section `sec`'s heading over a grid's cells.
pub(super) fn grid_heading(data: Option<&ViewData>, sec: usize, p: &Palette) -> Option<El> {
    data.and_then(|d| titled(d, sec)).map(|(t, sub)| section_heading(t, sub, p))
}

/// A grid's lines in their viewport (`key`): each heading, and each line of cells by the first
/// cell's index; `line_h` is a line of cells' height.
pub(super) fn grid_laid(s: &App, lines: &[GridLine], picked: usize, line_h: f32) -> scroll::Lines {
    let heights = lines.iter().map(|l| if let GridLine::Heading(_) = l { heading_line() } else { line_h }).collect();
    let keys = lines
        .iter()
        .enumerate()
        .map(|(n, l)| match l {
            GridLine::Heading(_) => format!("heading-{n}"),
            GridLine::Cells(c) => format!("cells-{}", c.first().copied().unwrap_or_default()),
        })
        .collect();
    let focus = lines.iter().position(|l| matches!(l, GridLine::Cells(c) if c.contains(&picked))).unwrap_or(0);
    let lead = scroll::lead(focus, |n| matches!(lines[n], GridLine::Heading(_)));
    scroll::Lines::new(key(s), keys, heights, focus, lead).cover(metrics::foot_height()).height(metrics::body_height() - 2.0)
}

/// How a glyph grid of `cols` columns draws: each cell's width and height.
fn glyph_cells(cols: usize) -> (f32, f32) {
    let cell_w = (metrics::PANEL.0 - 2.0 * metrics::list_inset() - GLYPH_GAP * (cols - 1) as f32) / cols as f32;
    (cell_w, if cols <= 5 { 84.0 } else { 76.0 })
}

/// Space between a glyph grid's cells, across and down.
const GLYPH_GAP: f32 = 6.0;

/// The glyph grid's lines, for `scroll::reveal`.
pub(super) fn glyphs_laid(s: &App, cols: usize, picked: usize) -> scroll::Lines {
    let data = s.launcher.stack.last().and_then(Frame::data);
    grid_laid(s, &grid_lines(&items::rows(s), data, cols), picked, glyph_cells(cols).1 + GLYPH_GAP)
}

/// A grid of glyphs (emoji): equal cells across the panel, under their sections' headings. It
/// scrolls by wheel or trackpad, as a list does.
pub fn grid(s: &App, cols: usize, picked: usize, p: &Palette, area: El) -> El {
    let rows = items::rows(s);
    let data = s.launcher.stack.last().and_then(Frame::data);
    if rows.is_empty() {
        return empty(s, data, p, area);
    }
    let lines = grid_lines(&rows, data, cols);
    let (_, cell_h) = glyph_cells(cols);
    let laid = grid_laid(s, &lines, picked, cell_h + GLYPH_GAP);
    let p = *p;
    area.child(scroll::viewport(s, &laid, move |s: &App, n| glyph_line(s, &lines[n], &rows, cols, picked, &p)).grow(1.0).mt(4.0))
}

/// One line of a glyph grid: a heading, or a strip of cells. Narrow cells show only the glyph
/// (the footer names the pick).
fn glyph_line(s: &App, line: &GridLine, rows: &[Row], cols: usize, picked: usize, p: &Palette) -> El {
    let data = s.launcher.stack.last().and_then(Frame::data);
    let cells = match line {
        GridLine::Heading(sec) => return grid_heading(data, *sec, p).unwrap_or_else(el),
        GridLine::Cells(c) => c,
    };
    let (cell_w, cell_h) = glyph_cells(cols);
    let titled_cells = cols <= 5;
    let glyph_style = rune::tok::TextStyle { size: if titled_cells { 30.0 } else { 34.0 }, ..type_::body() }.lh(42.0);
    let mut strip = row().w_full().gap(GLYPH_GAP).pb(GLYPH_GAP);
    for &i in cells {
        let item = &rows[i];
        let selected = i == picked;
        // Quiet tiles; the pick is the tinted one with a ring, and it glides between cells.
        let ink = if selected { p.selection_text } else { p.text };
        let mut pick = rycast_ui::widgets::pick_slot("pick-cell", selected, 10.0, p);
        if selected {
            pick = pick.border(2.0, p.focus);
        }
        let glyph = match &item.icon {
            Icon::Glyph(g) => g.as_str(),
            _ => "",
        };
        let mut cell = col()
            .key(format!("cell-{i}"))
            .w(cell_w)
            .h(cell_h)
            .radius(10.0)
            .fill(p.control.alpha(p.control.a * 0.55))
            .hover_fill(p.control)
            .center()
            .gap(4.0)
            .child(pick)
            .child(text(glyph).font(glyph_style).color(ink));
        if titled_cells {
            cell = cell.child(text(item.title.as_str()).font(type_::label()).color(ink).truncate().px(6.0));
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
    strip
}

/// The search bar's dropdown trigger, as Raycast's: the picked choice's icon and title and a
/// chevron (up while the menu is open), on a quiet rounded fill.
pub fn dropdown_button(s: &App, d: &Dropdown, filter: Option<&str>, open: bool, p: &Palette) -> El {
    let picked = d.options.iter().find(|o| Some(o.value.as_str()) == filter).or(d.options.first());
    let mut b = row().key("dropdown").h(30.0).pl(10.0).pr(8.0).gap(7.0).center_y().radius(8.0).fill(if open { p.selection } else { p.control }).max_w(260.0);
    if let Some(o) = picked.filter(|o| o.icon != Icon::None) {
        b = b.child(crate::images::icon(s, &o.icon, 16.0, false, p));
    }
    b = b.child(text(d.title_of(filter).unwrap_or("All")).font(type_::label()).color(p.text).truncate()).child(chevron(open, p));
    // A click keeps the search field focused: it owns the arrows and ↵ that drive the open
    // dropdown, so taking focus here left them dead.
    let b = b.preserve_focus_on_press(true).on_press_tx(|s: &mut App, tx: &mut Tx| {
        toggle_dropdown(s, tx);
    });
    match &d.tooltip {
        Some(t) => b.help(t.as_str()),
        None => b,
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

/// The dropdown's choices that match the menu's search field, as indices into its options;
/// `Phase::Dropdown`'s `picked` indexes this list.
pub fn choices(s: &App) -> Vec<usize> {
    let Some(d) = s.launcher.stack.last().and_then(Frame::data).and_then(|d| d.dropdown.as_ref()) else { return Vec::new() };
    let find = s.launcher.find.text.as_str();
    (0..d.options.len()).filter(|&n| super::finds(find, &d.options[n].title)).collect()
}

/// One line of the dropdown's menu: a section's heading, the line between sections, or the
/// `n`th choice shown.
#[derive(Clone, Copy)]
enum Choice {
    Heading(usize),
    Rule,
    Row(usize),
}

/// The dropdown's menu's width, and a row's height in it.
const MENU_W: f32 = 280.0;
const CHOICE_H: f32 = 34.0;

/// The open dropdown (⌘P) as Raycast draws it: a menu under its button, with "Search…" at the
/// top that narrows the choices, a checkbox on the current one, and its sections under their
/// headings with a line between. Unlike Raycast's, it stays inside the launcher's border, as ⌘K
/// does (Ryan, Dec 10: Raycast's spills out of the window).
pub fn dropdown_popover(s: &App, picked: usize, p: &Palette) -> El {
    let menu = rycast_ui::motion::popover(popover("dropdown-menu", MENU_W, p), (1.0, 0.0)).pin(None, Some(metrics::search_height() - 6.0), Some(metrics::bar_inset()), None);
    let find = row().h(super::panel::FIND_H).px(14.0).center_y().child(super::panel::find_field(s, "Search…", p));
    let Some((lines, laid)) = choice_layout(s, picked) else { return menu };
    let mut body = col().w_full().py(6.0).gap(0.0);
    if lines.is_empty() {
        body = body.child(row().h(CHOICE_H).px(10.0).mx(6.0).center_y().child(text("No matches").font(type_::body()).color(p.tertiary_text)));
    } else {
        let p = *p;
        let h = laid.total().min(laid.height);
        body = body.child(scroll::viewport(s, &laid, move |s: &App, n| choice_line(s, lines[n], picked, &p)).h(h));
    }
    menu.child(find).child(popover_rule(p).my(0.0)).child(body)
}

/// The open dropdown's lines in their viewport, or `None` when the top view has no dropdown.
fn choice_layout(s: &App, picked: usize) -> Option<(Vec<Choice>, scroll::Lines)> {
    let d = s.launcher.stack.last().and_then(Frame::data).and_then(|d| d.dropdown.as_ref())?;
    let shown = choices(s);
    let mut lines = Vec::new();
    let mut last = None;
    for (k, &n) in shown.iter().enumerate() {
        let o = &d.options[n];
        if last.is_some_and(|l| l != o.section) {
            lines.push(Choice::Rule);
        }
        if last != Some(o.section) && d.sections.get(o.section).is_some_and(|s| s.title.is_some()) {
            lines.push(Choice::Heading(o.section));
        }
        last = Some(o.section);
        lines.push(Choice::Row(k));
    }
    let heights = lines
        .iter()
        .map(|l| match l {
            Choice::Heading(_) => 26.0,
            Choice::Rule => 9.0,
            Choice::Row(_) => CHOICE_H,
        })
        .collect();
    let keys = lines
        .iter()
        .enumerate()
        .map(|(n, l)| match l {
            Choice::Heading(_) => format!("choice-heading-{n}"),
            Choice::Rule => format!("choice-rule-{n}"),
            Choice::Row(k) => format!("choice-{k}"),
        })
        .collect();
    let focus = lines.iter().position(|l| matches!(l, Choice::Row(k) if *k == picked)).unwrap_or(0);
    let lead = scroll::lead(focus, |n| !matches!(lines[n], Choice::Row(_)));
    let budget = metrics::body_height() - metrics::foot_height() - super::panel::FIND_H - 12.0;
    let laid = scroll::Lines::new("dropdown-choices".into(), keys, heights, focus, lead).height(budget);
    Some((lines, laid))
}

/// The open dropdown's lines, for `scroll::reveal`.
pub(super) fn choices_laid(s: &App, picked: usize) -> Option<scroll::Lines> {
    choice_layout(s, picked).map(|(_, laid)| laid)
}

/// One line of the dropdown's menu.
fn choice_line(s: &App, line: Choice, picked: usize, p: &Palette) -> El {
    let Some(frame) = s.launcher.stack.last() else { return el() };
    let Some(d) = frame.data().and_then(|d| d.dropdown.as_ref()) else { return el() };
    let k = match line {
        Choice::Heading(sec) => {
            return match d.sections.get(sec).and_then(|s| s.title.as_deref()) {
                Some(t) => popover_heading(t, None, p).mx(6.0),
                None => el(),
            };
        }
        // A line between sections, edge to edge, padded rather than margined: a virtual row's
        // height leaves its margins out.
        Choice::Rule => return col().w_full().py(4.0).child(popover_rule(p).my(0.0)),
        Choice::Row(k) => k,
    };
    let Some(o) = choices(s).get(k).map(|&n| &d.options[n]) else { return el() };
    let current = Some(&o.value) == frame.live.filter.as_ref();
    let selected = k == picked;
    let mut r = row().key(format!("choice-{k}")).h(CHOICE_H).mx(6.0).px(8.0).gap(9.0).center_y().radius(metrics::row_radius()).hover_fill(rycast_ui::widgets::hovered(p));
    r = r.child(rycast_ui::widgets::pick_slot("pick-choice", selected, metrics::row_radius(), p));
    // One choice at a time: a tick, not a checkbox (which reads as many).
    r = r.child(rycast_ui::widgets::chosen_mark(current, p));
    if o.icon != Icon::None {
        r = r.child(crate::images::icon(s, &o.icon, 16.0, selected, p));
    }
    r = r.child(text(o.title.as_str()).font(type_::body()).color(if selected { p.selection_text } else { p.text }).truncate());
    r.on_press_tx(move |s: &mut App, tx: &mut Tx| {
        let count = choices(s).len();
        super::view::dispatch(s, Event::Pick { index: k, count }, tx);
        super::view::dispatch(s, Event::Submit { count }, tx);
    })
}

/// The header block's height: the rows start under it.
const HEADER_HEIGHT: f32 = 104.0;

/// The top view's list header, while the search field is empty (typing is about the rows).
fn header(s: &App) -> Option<&ListHeader> {
    if !s.launcher.query.text.is_empty() {
        return None;
    }
    s.launcher.stack.last().and_then(Frame::data).filter(|d| matches!(d.kind, super::views::ViewKind::List)).and_then(|d| d.header.as_ref())
}

/// `src` with its `**…**` spans bold in `strong`, the rest in `base`.
fn marked(src: &str, base: rune::Color, strong: rune::Color) -> El {
    let mut out = String::with_capacity(src.len());
    let mut spans = Vec::new();
    for (n, part) in src.split("**").enumerate() {
        let at = out.len();
        out.push_str(part);
        if n % 2 == 1 {
            spans.push(Span::new(at, out.len()).weight(600.0).color(strong));
        }
    }
    rich(&out, spans).color(base)
}

/// A list's header (Raycast's My Schedule greeting): the title, its line and caption at the
/// left, the aside at the right.
fn header_block(h: &ListHeader, p: &Palette) -> El {
    let mut title = type_::hero();
    title.size = 22.0;
    title.weight = 700.0;
    let mut left = col().w(360.0).gap(6.0).child(text(h.title.as_str()).font(title).color(p.text).truncate());
    if let Some(b) = &h.body {
        left = left.child(marked(b, p.secondary_text, p.text).font(type_::row_detail()).wrap().w_full());
    }
    if let Some(c) = &h.caption {
        left = left.child(marked(c, p.tertiary_text, p.secondary_text).font(type_::caption()));
    }
    let mut block = row().key("list-header").h(HEADER_HEIGHT).px(16.0).pt(8.0).gap(36.0).child(left);
    if let Some(a) = &h.aside {
        block = block.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(6.0)
                .pt(6.0)
                .child(text(a.label.as_str()).font(type_::caption()).color(p.secondary_text))
                .child(marked(&a.body, p.secondary_text, p.text).font(type_::row_detail()).wrap().w_full()),
        );
    }
    block
}

/// A row with a fixed-width column (`lead`) between its icon and title.
fn lead_row(key: String, lead: RowIcon<'_>, column: &str, title: &str, selected: bool, p: &Palette) -> El {
    let ink = if selected { p.selection_text } else { p.text };
    let quiet = quiet_on(selected, p);
    row()
        .key(key)
        .h(metrics::row_height())
        .px(8.0)
        .gap(12.0)
        .radius(metrics::row_radius())
        .center_y()
        .hover_fill(rycast_ui::widgets::hovered(p))
        .child(pick_slot("pick", selected, metrics::row_radius(), p))
        .child(row_icon(lead, selected, p))
        .child(marked(column, quiet, ink).font(type_::row_detail()).w(156.0))
        .child(text(title).font(type_::row()).color(ink).truncate())
        .child(spacer())
}
