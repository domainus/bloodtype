//! The compositor that draws a theme's effects (`[effects.<id>]`, `rycast_ui::looks`): Rune's
//! default frame, plus Rune's effects (`rune-fx`) painted at the slots `looks::dress` and
//! `looks::under` put on the surfaces. With no effects in the theme there are no slots, and the
//! frame is Rune's own: nothing more is drawn and nothing keeps the window awake.
//!
//! After Rune's `compose` docs: one `FxRenderer` for the frame, every slot's layer prepared
//! before the passes open, and each drawn at its slot inside whatever isolated layer it sits in
//! (a theme shader's), with that layer's backdrop when it reads one (a CRT, a chroma split).

use std::collections::HashMap;

use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::EffectPhase;
use rune::wgpu;
use rune_fx::{FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, Shape};
use rycast_ui::looks::{self, Place};

use crate::App;

/// The GPU side of the effects: made on the frame's device, and again if that changes.
struct Gpu {
    key: DeviceKey,
    fx: FxRenderer,
    formats: Vec<wgpu::TextureFormat>,
}

#[derive(Default)]
pub struct Effects {
    gpu: Option<Gpu>,
    /// Whether the last frame drew an effect: while it does, frames keep coming (effects move).
    drew: bool,
}

impl Compositor<App> for Effects {
    fn render(&mut self, f: &mut Frame<'_, App>) {
        let (device, queue, clear) = (f.device, f.queue, f.rt.clear_color());
        f.ui.prepare(device, queue, &mut f.rt.text.atlas, &f.rt.instances, f.size);
        let looks = looks::current();
        // Each effect slot becomes a layer, in painter order, by its index in the frame.
        let (t, reduced) = (f.rt.t as f32, f.rt.reduced_motion());
        let mut layers = Vec::new();
        let mut slots = Vec::new();
        let mut at: HashMap<u32, usize> = HashMap::new();
        let mut scale = 1.0;
        for slot in f.rt.effect_slots() {
            let Some(effect) = looks.effect(slot.mark) else { continue };
            let s = slot.scale.max(0.01);
            scale = s;
            let [x, y, w, h] = slot.rect;
            let shape = Shape::rounded(x / s, y / s, w / s, h / s, slot.instance.radii[0] / s);
            let mut layer: FxLayer = effect.fx.clone().on(shape).at(t);
            layer.place = match effect.place {
                Place::Under => rune_fx::Place::Under,
                Place::Over => rune_fx::Place::Over,
            };
            layer.reduced_motion = reduced;
            layer.opacity = slot.opacity;
            at.insert(slot.index, layers.len());
            layers.push(layer);
            slots.push(FxSlot::default().scale(s));
        }
        self.drew = !layers.is_empty();
        if layers.is_empty() {
            f.ui.draw_with(f.encoder, f.target, clear, &mut |_, _| {});
            return;
        }
        let key = f.device_key();
        let gpu = match &mut self.gpu {
            Some(g) if g.key == key => g,
            slot => slot.insert(Gpu { key, fx: FxRenderer::new(device, f.format, FxOptions { dither: true }), formats: vec![f.format] }),
        };
        gpu.fx.set_srgb_blend(f.ui.srgb_blend());
        gpu.fx.set_fade_stops(f.rt.fade_stops());
        let frame = FxFrame { viewport: [f.size.0, f.size.1], scale, layers: &layers, backdrop: None, sources: &[] };
        gpu.fx.prepare_with_slots(device, queue, &frame, &slots);
        f.ui.draw_with_backdrop(f.encoder, f.target, clear, &mut |phase, site| {
            let Some(&i) = at.get(&site.index) else { return };
            match phase {
                EffectPhase::Backdrop(_) => {
                    if let Some(backdrop) = site.backdrop {
                        gpu.fx.set_layer_backdrop(device, backdrop, i);
                    }
                }
                EffectPhase::Draw(pass) => {
                    if !gpu.formats.contains(&site.format) {
                        gpu.fx.add_format(device, site.format);
                        gpu.formats.push(site.format);
                    }
                    gpu.fx.draw_layer_in(pass, site.format, site.origin, i);
                }
            }
        });
    }

    fn release_gpu(&mut self) {
        self.gpu = None;
    }

    fn animating(&self) -> bool {
        self.drew
    }

    fn draws_own(&self) -> bool {
        self.drew
    }
}
