//! The banner (`Banner.Show`): a small alert in the middle of the screen, over every app, that
//! never takes focus, with a Cancel button and up to two more whose press settles the plugin's
//! Promise. It is how a plugin offers something while the launcher is closed: Raycast's "Do you
//! want to join the Zoom event?" prompt is a banner a calendar plugin shows, not a feature of its
//! own, and it is drawn the way Raycast draws that prompt (a macOS alert: the icon or a calendar
//! date tile at the top left, a bold title, the question under it, then capsule buttons side by
//! side). A Rune overlay like the HUD, but interactive. Its phases are one explicit state ([`Phase`]) with one
//! transition function ([`step`]); its timeout runs on the frame clock. Headless runs draw no
//! overlays: `--scene banner` draws the card in the launcher's place instead.

use rune::{Align, Color, Cx, El, Image, OverlayHandle, OverlaySpec, ScreenEdge, Tx, col, el, row, text};
use rycast_catalog::Icon;
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_plugin_runtime::Data;
use rycast_ui::Palette;

use crate::App;
use crate::plugin_host::done::Done;
use crate::shell::core::{Inbox, Msg};

/// The card's width (Raycast's meeting prompt is about this wide); the overlay is the card plus
/// [`MARGIN`] around it for the shadow, and as tall as its words need.
const WIDTH: f32 = 260.0;
const MARGIN: f32 = 24.0;
/// The icon's (or date tile's) side.
const ICON: f32 = 52.0;
const TITLE: rune::tok::TextStyle = rune::tok::TextStyle::new(13.0, 600.0);
const BODY: rune::tok::TextStyle = rune::tok::TextStyle::new(12.0, 400.0);
const BUTTON: rune::tok::TextStyle = rune::tok::TextStyle::new(13.0, 500.0);
const MONTH: rune::tok::TextStyle = rune::tok::TextStyle::new(10.0, 700.0);
const DAY: rune::tok::TextStyle = rune::tok::TextStyle::new(26.0, 600.0);
const WAKE: rune::WakeKey = rune::WakeKey::new(0x0000_6261_6e6e_6572); // "banner"

/// A banner as a plugin asked for it (`BannerSpec`), read once here.
#[derive(Clone, Debug)]
pub struct Spec {
    pub plugin: String,
    pub id: Option<String>,
    pub title: String,
    pub message: Option<String>,
    pub icon: Icon,
    /// A day to draw as a calendar tile in the icon's place: (month, day of month), "DEC", 17.
    pub date: Option<(String, i8)>,
    /// (id, title), at most two; the first is the primary one.
    pub buttons: Vec<(String, String)>,
    /// Seconds before it goes by itself; `None` stays until pressed.
    pub timeout: Option<f64>,
}

impl Spec {
    pub fn from_call(plugin: &str, arg: &Data) -> Result<Self, String> {
        let text = |k: &str| arg.get(k).as_str().map(str::to_owned);
        let title = text("title").filter(|t| !t.trim().is_empty()).ok_or("a banner needs a `title`")?;
        let buttons = match arg.get("actions") {
            Data::List(list) => list.iter().filter_map(|a| Some((a.get("id").as_str()?.to_owned(), a.get("title").as_str()?.to_owned()))).take(2).collect(),
            _ => Vec::new(),
        };
        let icon = match arg.get("icon") {
            Data::Nil => Icon::None,
            d => {
                let mut d = d.clone();
                rycast_plugin_runtime::qualify_assets(&mut d, plugin);
                d.decode::<Icon>().map_err(|e| format!("banner icon: {e}"))?
            }
        };
        let timeout = arg.get("timeout").as_f64().filter(|t| *t > 0.0);
        let date = arg.get("date").as_f64().and_then(|ms| day(ms as i64));
        Ok(Spec { plugin: plugin.to_owned(), id: text("id"), title, message: text("message"), icon, date, buttons, timeout })
    }
}

/// A moment (ms since the epoch) as the local day's tile: its month, short and upper-cased, and
/// its day of the month.
fn day(ms: i64) -> Option<(String, i8)> {
    let at = jiff::Timestamp::from_millisecond(ms).ok()?.to_zoned(jiff::tz::TimeZone::system());
    Some((at.strftime("%b").to_string().to_uppercase(), at.day()))
}

impl Spec {
    /// The overlay's height for this banner's words: wrapped title and message, measured roughly
    /// (Rune fits the height to the content; this only centres it on the screen).
    fn height(&self) -> f32 {
        let lines = |s: &str, per: usize| s.chars().count().div_ceil(per).max(1) as f32;
        let words = lines(&self.title, 30).min(3.0) * 17.0 + self.message.as_deref().map_or(0.0, |m| 6.0 + lines(m, 36).min(4.0) * 16.0);
        let buttons = if self.buttons.len() > 1 { 3.0 * 36.0 } else { 36.0 };
        2.0 * MARGIN + 32.0 + ICON + 14.0 + words + 16.0 + buttons
    }
}

/// What the overlay draws: the spec's words, the icon decoded, the theme's colours, and the
/// inbox its buttons report to.
#[derive(Clone)]
pub struct BannerView {
    pub title: String,
    pub message: Option<String>,
    pub icon: Option<(Image, Option<Color>)>,
    /// The icon asked for, kept to decode again once its picture has loaded.
    pub source: Icon,
    pub glyph: Option<String>,
    pub date: Option<(String, i8)>,
    pub buttons: Vec<(String, String)>,
    /// Which showing this is, so a press on a replaced banner is ignored.
    pub generation: u64,
    pub inbox: Option<Inbox>,
    pub palette: Palette,
}

impl Default for BannerView {
    fn default() -> Self {
        Self { title: String::new(), message: None, icon: None, source: Icon::None, glyph: None, date: None, buttons: Vec::new(), generation: 0, inbox: None, palette: Palette::base(rycast_ui::Appearance::Dark) }
    }
}

/// A press on the card: a button's id, or `None` for Cancel.
#[derive(Debug)]
pub struct Press {
    pub generation: u64,
    pub action: Option<String>,
}

fn press(v: &BannerView, action: Option<String>) {
    if let Some(inbox) = &v.inbox {
        inbox.send(Msg::Engine(crate::plugin_host::engines::EngineEvent::Banner(Press { generation: v.generation, action })));
    }
}

/// The card, as Raycast's meeting prompt (a macOS alert): the icon or date tile at the top left,
/// the title in bold and the message under it, both wrapping, then the buttons. Cancel and one
/// button sit side by side as equal capsules, Cancel first; with two buttons all three stack,
/// the primary on top, as macOS stacks an alert's buttons when there are more than two.
pub fn card(v: &BannerView) -> El {
    let p = &v.palette;
    let icon = match (&v.date, &v.icon, &v.glyph) {
        (Some((month, day)), _, _) => date_tile(month, *day, p),
        (None, Some((img, tint)), _) => {
            let e = el().size(ICON, ICON).pixels_fit(img.pixels(), rune::SurfaceFit::Fit);
            match tint {
                Some(t) => e.pixels_tint(*t),
                None => e,
            }
        }
        (None, None, Some(g)) => el().size(ICON, ICON).center().radius(12.0).fill(p.control).child(text(g.as_str()).font(DAY).color(p.text)),
        (None, None, None) => el().size(0.0, 0.0),
    };
    let mut card = col().key("banner").w(WIDTH).padding(16.0).gap(6.0).radius(22.0).fill(p.raised.alpha(0.98)).border(1.0, p.border).shadow(10.0, 30.0, p.shadow);
    card = card.child(icon).child(el().h(8.0)).child(text(v.title.as_str()).font(TITLE).color(p.text).w_full().wrap().max_lines(3));
    if let Some(m) = &v.message {
        card = card.child(text(m.as_str()).font(BODY).color(p.text.alpha(0.85)).w_full().wrap().max_lines(4));
    }
    let cancel = capsule("banner-cancel", "Cancel", p.secondary_text, p).on_press(|v: &mut BannerView| press(v, None));
    let actions = v.buttons.iter().enumerate().map(|(n, (id, title))| {
        let id = id.clone();
        capsule(format!("banner-button-{n}"), title, p.text, p).on_press(move |v: &mut BannerView| press(v, Some(id.clone())))
    });
    let buttons = if v.buttons.len() > 1 {
        col().w_full().gap(8.0).children(actions.chain([cancel]).map(|b| b.w_full()))
    } else {
        row().w_full().gap(8.0).child(cancel.grow(1.0)).children(actions.map(|b| b.grow(1.0)))
    };
    card.child(el().h(10.0)).child(buttons)
}

/// One of the card's buttons: a grey capsule, its label in `ink` (Cancel's quieter).
fn capsule(key: impl Into<String>, label: &str, ink: Color, p: &Palette) -> El {
    row().key(key.into()).h(28.0).px(12.0).center().radius(14.0).fill(p.control).hover_brightness(if p.is_dark() { 1.2 } else { 0.94 }).press_scale(0.97).child(text(label).font(BUTTON).color(ink).truncate())
}

/// A day as Calendar's tile: the month in a darker band along the top, the day large under it.
fn date_tile(month: &str, day: i8, p: &Palette) -> El {
    let band = if p.is_dark() { Color::BLACK.alpha(0.28) } else { Color::BLACK.alpha(0.08) };
    col()
        .size(ICON, ICON)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(p.control)
        .border(1.0, p.border)
        .child(row().w_full().h(17.0).center().fill(band).child(text(month).font(MONTH).color(p.text)))
        .child(row().w_full().grow(1.0).center().child(text(day.to_string()).font(DAY).color(p.text)))
}

fn view(v: &BannerView, _cx: &mut Cx<BannerView>) -> El {
    row().w_full().padding(MARGIN).justify_center().child(card(v))
}

/// The overlay's spec, for `shell::window` to create once with the window.
pub fn spec() -> OverlaySpec<BannerView> {
    let mut o = OverlaySpec::new("Rycast Banner", (WIDTH + 2.0 * MARGIN, 0.0), view);
    (o.edge, o.margin, o.align, o.inset, o.interactive) = (ScreenEdge::Top, 200.0, Align::Center, 0.0, true);
    o.fit_content_height()
}

/// Where the banner is.
#[derive(Default)]
pub enum Phase {
    #[default]
    Hidden,
    /// Showing; `done` hears the press. `due` is when it times out (set by the first tick).
    Showing { plugin: String, id: Option<String>, generation: u64, done: Option<Done>, timeout: Option<f64>, due: Option<f64> },
}

pub enum Event {
    Show(Spec, Done),
    Hide { plugin: String, id: String },
    Pressed(Press),
    Tick(f64),
}

pub enum Effect {
    /// Draw this showing.
    Draw(Spec, u64),
    /// Take the card down.
    Close,
    /// Settle a `Show` Promise: the button's id, or null.
    Settle(Done, Option<String>),
    Wake(f64),
}

/// The banner's transition.
pub fn step(phase: &mut Phase, generation: &mut u64, ev: Event) -> Vec<Effect> {
    let mut fx = Vec::new();
    match ev {
        Event::Show(spec, done) => {
            // A new banner replaces the one showing; the old one's Promise hears null.
            if let Phase::Showing { done: Some(old), .. } = std::mem::take(phase) {
                fx.push(Effect::Settle(old, None));
            }
            *generation += 1;
            *phase = Phase::Showing { plugin: spec.plugin.clone(), id: spec.id.clone(), generation: *generation, done: Some(done), timeout: spec.timeout, due: None };
            fx.push(Effect::Draw(spec, *generation));
        }
        Event::Hide { plugin, id } => {
            if matches!(phase, Phase::Showing { plugin: p, id: Some(i), .. } if *p == plugin && *i == id) {
                if let Phase::Showing { done: Some(d), .. } = std::mem::take(phase) {
                    fx.push(Effect::Settle(d, None));
                }
                fx.push(Effect::Close);
            }
        }
        Event::Pressed(Press { generation: g, action }) => {
            if matches!(phase, Phase::Showing { generation, .. } if *generation == g) {
                if let Phase::Showing { done: Some(d), .. } = std::mem::take(phase) {
                    fx.push(Effect::Settle(d, action));
                }
                fx.push(Effect::Close);
            }
        }
        Event::Tick(now) => match phase {
            Phase::Showing { timeout: Some(t), due: due @ None, .. } => {
                *due = Some(now + *t);
                fx.push(Effect::Wake(now + *t));
            }
            Phase::Showing { due: Some(at), .. } if now >= *at => {
                if let Phase::Showing { done: Some(d), .. } = std::mem::take(phase) {
                    fx.push(Effect::Settle(d, None));
                }
                fx.push(Effect::Close);
            }
            _ => {}
        },
    }
    fx
}

#[derive(Default)]
pub struct BannerState {
    pub phase: Phase,
    generation: u64,
    /// The overlay, once the window made it (`--scene banner` drops it).
    pub overlay: Option<OverlayHandle<BannerView>>,
    /// The last card drawn, for `--scene banner`.
    pub shown: Option<BannerView>,
}

pub static BANNER: Slot<BannerState> = Slot::new();

pub struct BannerFeature;

impl Feature<App> for BannerFeature {
    fn id(&self) -> &'static str {
        "banner"
    }

    fn register(&self, b: &mut KernelBuilder<App>) {
        b.register_slot(&BANNER);
    }
}

/// Hands the banner its overlay (at startup).
pub fn install(s: &mut App, overlay: OverlayHandle<BannerView>) {
    s.kernel.slots.get_mut(&BANNER).overlay = Some(overlay);
}

pub fn handle(s: &mut App, ev: Event, tx: &mut Tx) {
    let st = s.kernel.slots.get_mut(&BANNER);
    let fx = step(&mut st.phase, &mut st.generation, ev);
    for e in fx {
        match e {
            Effect::Draw(spec, generation) => draw(s, spec, generation),
            Effect::Close => {
                let st = s.kernel.slots.get_mut(&BANNER);
                st.shown = None;
                if let Some(o) = &st.overlay {
                    o.fade_out(std::time::Duration::from_millis(200));
                }
            }
            Effect::Settle(done, action) => done.complete(action.map_or(Data::Nil, Data::String)),
            Effect::Wake(at) => tx.wake_at_key(WAKE, at),
        }
    }
}

/// The frame clock: starts and runs out the timeout.
pub fn tick(s: &mut App, now: f64, tx: &mut Tx) {
    if !matches!(s.kernel.slots.get(&BANNER).phase, Phase::Showing { .. }) {
        return;
    }
    if let Some(mut v) = s.kernel.slots.get(&BANNER).shown.clone()
        && refresh(s, &mut v, crate::theme::palette_now(s))
    {
        let st = s.kernel.slots.get_mut(&BANNER);
        if let Some(o) = &st.overlay {
            let drawn = v.clone();
            o.update(move |hv, _tx| *hv = drawn);
        }
        st.shown = Some(v);
    }
    handle(s, Event::Tick(now), tx);
}

/// The card in the launcher's place, once `--scene banner` dropped the overlay (headless
/// snapshots draw no overlays).
pub fn headless(s: &App, system_dark: bool) -> Option<El> {
    let st = s.kernel.slots.get(&BANNER);
    if st.overlay.is_some() {
        return None;
    }
    let mut v = st.shown.clone()?;
    refresh(s, &mut v, crate::theme::palette(s, system_dark));
    Some(row().w_full().h_full().center().child(card(&v)))
}

/// Brings a drawn card up to date: the theme's colours now, and its icon once the picture
/// has loaded (pictures decode off the UI thread). Whether anything changed.
fn refresh(s: &App, v: &mut BannerView, palette: Palette) -> bool {
    let mut changed = false;
    if palette != v.palette {
        v.palette = palette;
        v.icon = None;
        changed = true;
    }
    if v.icon.is_none() && let Some(icon) = crate::images::still(s, &v.source, ICON, &v.palette) {
        v.icon = Some(icon);
        changed = true;
    }
    changed
}

/// `--scene banner`: My Schedule's "starting soon" banner, as the plugin shows it.
pub fn scene(s: &mut App) {
    s.kernel.slots.get_mut(&BANNER).overlay = None;
    let spec = Spec {
        plugin: "my-schedule".into(),
        id: Some("meeting".into()),
        title: "Eng Demos + Customer Stories (Bi-Weekly)".into(),
        message: Some("Starts in 1 min. Do you want to join the Google Meet event?".into()),
        icon: Icon::None,
        date: day(rycast_platform::wall_ms() as i64),
        buttons: vec![("join".into(), "Join Event".into())],
        timeout: None,
    };
    draw(s, spec, 1);
}

fn draw(s: &mut App, spec: Spec, generation: u64) {
    let palette = crate::theme::palette_now(s);
    let icon = match &spec.icon {
        Icon::None => crate::plugin_host::icon(s, &spec.plugin),
        i => i.clone(),
    };
    let glyph = match &icon {
        Icon::Glyph(g) => Some(g.clone()),
        _ => None,
    };
    let margin = centred(spec.height());
    let v = BannerView {
        title: spec.title,
        message: spec.message,
        icon: crate::images::still(s, &icon, ICON, &palette),
        source: icon,
        glyph,
        date: spec.date.clone(),
        buttons: spec.buttons.clone(),
        generation,
        inbox: Some(crate::shell::core::core(s).inbox.clone()),
        palette,
    };
    let st = s.kernel.slots.get_mut(&BANNER);
    st.shown = Some(v.clone());
    let Some(overlay) = &st.overlay else {
        eprintln!("rycast: banner: {}", v.title);
        return;
    };
    overlay.place(ScreenEdge::Top, margin);
    overlay.update(move |hv, _tx| *hv = v);
    overlay.fade_in(std::time::Duration::from_millis(160));
}

/// How far from the top of the main screen a card this tall sits to be in its middle: a little
/// above the true middle, where macOS puts its alerts and Raycast its window.
fn centred(height: f32) -> f32 {
    let displays = rune::displays();
    let Some(d) = displays.iter().find(|d| d.primary).or(displays.first()) else { return 200.0 };
    let scale = if d.scale > 0.0 { d.scale } else { 1.0 };
    let screen = (f64::from(d.size.1) / scale) as f32;
    (screen * 0.45 - height / 2.0).max(MARGIN)
}
