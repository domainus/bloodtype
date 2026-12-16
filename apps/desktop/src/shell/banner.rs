//! The banner (`Banner.Show`): a card in the top right corner of the screen, over every app,
//! that never takes focus, with up to two buttons whose press settles the plugin's Promise. It
//! is how a plugin offers something while the launcher is closed: Raycast's "your meeting is
//! starting" prompt is a banner a calendar plugin shows, not a feature of its own. A Rune
//! overlay like the HUD, but interactive. Its phases are one explicit state ([`Phase`]) with one
//! transition function ([`step`]); its timeout runs on the frame clock. Headless runs draw no
//! overlays: `--scene banner` draws the card in the launcher's place instead.

use rune::{Align, Color, Cx, El, Image, OverlayHandle, OverlaySpec, ScreenEdge, Tx, col, el, row, spacer, text};
use rycast_catalog::Icon;
use rycast_kernel::{Feature, KernelBuilder, Slot};
use rycast_plugin_runtime::Data;
use rycast_ui::Palette;

use crate::App;
use crate::plugin_host::done::Done;
use crate::shell::core::{Inbox, Msg};

/// The overlay's size; the card fills it less a margin for its shadow.
const SIZE: (f32, f32) = (400.0, 132.0);
const TITLE: rune::tok::TextStyle = rune::tok::TextStyle::new(14.0, 600.0);
const BODY: rune::tok::TextStyle = rune::tok::TextStyle::new(13.0, 400.0);
const BUTTON: rune::tok::TextStyle = rune::tok::TextStyle::new(13.0, 500.0);
const WAKE: rune::WakeKey = rune::WakeKey::new(0x0000_6261_6e6e_6572); // "banner"

/// A banner as a plugin asked for it (`BannerSpec`), read once here.
#[derive(Clone, Debug)]
pub struct Spec {
    pub plugin: String,
    pub id: Option<String>,
    pub title: String,
    pub message: Option<String>,
    pub icon: Icon,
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
        Ok(Spec { plugin: plugin.to_owned(), id: text("id"), title, message: text("message"), icon, buttons, timeout })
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
    pub buttons: Vec<(String, String)>,
    /// Which showing this is, so a press on a replaced banner is ignored.
    pub generation: u64,
    pub inbox: Option<Inbox>,
    pub palette: Palette,
}

impl Default for BannerView {
    fn default() -> Self {
        Self { title: String::new(), message: None, icon: None, source: Icon::None, glyph: None, buttons: Vec::new(), generation: 0, inbox: None, palette: Palette::base(rycast_ui::Appearance::Dark) }
    }
}

/// A press on the card: a button's id, or `None` for its close button.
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

/// The card: icon, title and message, a close button, and the buttons along the bottom.
pub fn card(v: &BannerView) -> El {
    let p = &v.palette;
    let icon = match (&v.icon, &v.glyph) {
        (Some((img, tint)), _) => {
            let e = el().size(32.0, 32.0).pixels_fit(img.pixels(), rune::SurfaceFit::Fit);
            match tint {
                Some(t) => e.pixels_tint(*t),
                None => e,
            }
        }
        (None, Some(g)) => el().size(32.0, 32.0).center().radius(8.0).fill(p.control).child(text(g.as_str()).font(TITLE).color(p.text)),
        (None, None) => el().size(0.0, 32.0),
    };
    let mut words = col().gap(2.0).grow(1.0).min_w(0.0).child(text(v.title.as_str()).font(TITLE).color(p.text).truncate());
    if let Some(m) = &v.message {
        words = words.child(text(m.as_str()).font(BODY).color(p.secondary_text).truncate());
    }
    let close = el()
        .key("banner-close")
        .size(22.0, 22.0)
        .center()
        .radius(11.0)
        .hover_fill(p.control)
        .child(text("✕").font(BODY).color(p.secondary_text))
        .on_press(|v: &mut BannerView| press(v, None));
    let mut buttons = row().gap(8.0).child(spacer());
    for (n, (id, title)) in v.buttons.iter().enumerate() {
        let (fill, ink) = if n == 0 { (p.accent, Color::WHITE) } else { (p.control, p.text) };
        let id = id.clone();
        buttons = buttons.child(
            row()
                .key(format!("banner-button-{n}"))
                .h(28.0)
                .px(14.0)
                .center_y()
                .radius(7.0)
                .fill(fill)
                .child(text(title.as_str()).font(BUTTON).color(ink))
                .on_press(move |v: &mut BannerView| press(v, Some(id.clone()))),
        );
    }
    let top = row().gap(12.0).center_y().child(icon).child(words).child(close);
    let mut card = col().key("banner").w_full().padding(14.0).gap(12.0).radius(14.0).fill(p.raised.alpha(0.97)).border(1.0, p.border).shadow(8.0, 24.0, p.shadow).child(top);
    if !v.buttons.is_empty() {
        card = card.child(buttons);
    }
    card
}

fn view(v: &BannerView, _cx: &mut Cx<BannerView>) -> El {
    row().w_full().h_full().padding(10.0).items_start().child(card(v))
}

/// The overlay's spec, for `shell::window` to create once with the window.
pub fn spec() -> OverlaySpec<BannerView> {
    let mut o = OverlaySpec::new("Rycast Banner", SIZE, view);
    (o.edge, o.margin, o.align, o.inset, o.interactive) = (ScreenEdge::Top, 8.0, Align::End, 8.0, true);
    o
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
    Some(row().w_full().h_full().padding(24.0).items_start().child(el().w(SIZE.0).child(card(&v))))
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
    if v.icon.is_none() && let Some(icon) = crate::images::still(s, &v.source, 32.0, &v.palette) {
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
        title: "Design Review: Launcher v2".into(),
        message: Some("Starts in 1 min · Google Meet".into()),
        icon: serde_json::from_value(serde_json::json!({ "asset": "my-schedule/assets/video.png", "tint": "#34A853" })).unwrap_or_default(),
        buttons: vec![("join".into(), "Join".into())],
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
    let v = BannerView {
        title: spec.title,
        message: spec.message,
        icon: crate::images::still(s, &icon, 32.0, &palette),
        source: icon,
        glyph,
        buttons: spec.buttons,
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
    overlay.update(move |hv, _tx| *hv = v);
    overlay.fade_in(std::time::Duration::from_millis(160));
}
