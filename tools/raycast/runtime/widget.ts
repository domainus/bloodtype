// `Widget` and its templates as the card Blood Type draws: one thing to read large, or up to three
// lines. A card has no charts and no pages, so a chart shows its latest value and a long list its start.
import { component, type Node } from "./react";
import type { Panel } from "./actions";
import { flatten, toActions } from "./actions";
import { toImage } from "./images";

const template = (name: string, statics?: any) => component("Widget." + name, { Item: component(`Widget.${name}.Item`), ...statics });

export const Widget = {
  EmptyState: component("Widget.EmptyState"),
  Charts: template("Charts"),
  Gauges: template("Gauges", { Variant: { Ring: "ring", Dial: "dial" } }),
  List: template("List", { Layout: { Tiles: "tiles", Rows: "rows" } }),
  Stats: template("Stats"),
  Media: component("Widget.Media"),
  Status: component("Widget.Status"),
  Timer: component("Widget.Timer"),
};

const MOST_LINES = 3, MOST_ACTIONS = 3;
const words = (v: any): string => (v === null || v === undefined ? "" : typeof v === "object" && "value" in v ? words(v.value) : String(v));
const ms = (v: any): number | undefined => (v instanceof Date ? v.getTime() : typeof v === "number" ? v : undefined);
const part = (v: any): number | undefined => (typeof v === "number" && isFinite(v) ? Math.min(1, Math.max(0, v)) : undefined);
const line = (...all: any[]): string => all.map(words).filter(Boolean).join(" · ");
const accessories = (p: any): string => line(...(Array.isArray(p.accessories) ? p.accessories : []).map((a: any) => a && a.text));

function latest(points: any): string {
  const all = (Array.isArray(points) ? points : []).map((p: any) => (p && typeof p === "object" ? p.value : p)).filter((v: any) => typeof v === "number");
  return all.length ? String(Math.round(all[all.length - 1] * 100) / 100) : "";
}

/** An item's words: its name, and what it holds. */
function told(kind: string, p: any): { name: string; value: string; fraction?: number } {
  if (kind === "Charts") return { name: words(p.title), value: accessories(p) || latest(p.points) };
  if (kind === "List") return { name: words(p.title), value: line(p.subtitle, accessories(p)) };
  const fraction = part(p.fraction);
  return { name: line(p.title, p.subtitle), value: words(p.value) || (fraction === undefined ? "" : Math.round(fraction * 100) + "%"), fraction };
}

function items(kind: string, all: Node[]): any {
  const found = all.filter((n) => n.kind === `Widget.${kind}.Item`).map((n) => ({ ...told(kind, n.props), icon: n.props.icon }));
  if (!found.length) return undefined;
  if (found.length > 1) return { lines: found.slice(0, MOST_LINES).map((i) => (kind === "List" ? line(i.name, i.value) : i.value ? `${i.name}: ${i.value}` : i.name)) };
  const [one] = found;
  return kind === "List" ? { value: one.name, subtitle: one.value || undefined, image: toImage(one.icon) } : { value: one.value || one.name, subtitle: one.value ? one.name : undefined, progress: one.fraction };
}

function media(p: any): any {
  const m = p.media;
  if (!m) return undefined;
  const at = m.position + (m.isPlaying ? Math.max(0, Date.now() - ms(m.observedAt)!) / 1000 : 0);
  return { value: words(m.title), subtitle: words(m.artist) || undefined, image: toImage(m.artwork) || toImage(m.appIcon), progress: m.duration ? part(at / m.duration) : undefined };
}

function timer(p: any): any {
  const ends = ms(p.endsAt), started = ms(p.startedAt), paused = ms(p.pausedAt);
  if (ends === undefined && started === undefined) return undefined;
  const now = paused === undefined ? Date.now() : paused;
  const subtitle = line(p.subtitle, paused === undefined ? "" : "Paused") || undefined;
  if (ends === undefined) return { value: words(p.title), subtitle, date: paused === undefined ? started : undefined };
  const length = typeof p.duration === "number" && p.duration > 0 ? p.duration : undefined;
  return { value: words(p.title), subtitle, date: paused === undefined ? ends : undefined, progress: length ? part(1 - (ends - now) / length) : undefined };
}

/** What the card shows, or null for its heading alone. */
export function toCard(node: Node, panel: Panel): any {
  const p = node.props, kind = node.kind.slice("Widget.".length);
  const empty = node.children.find((n) => n.kind === "Widget.EmptyState");
  const shows = kind === "Status" ? { value: words(p.title), subtitle: words(p.subtitle) || undefined }
    : kind === "Media" ? media(p) : kind === "Timer" ? timer(p) : items(kind, node.children);
  const data = shows || (empty ? { value: words(empty.props.title), subtitle: words(empty.props.subtitle) || undefined } : {});
  const first = node.children.find((n) => n.props.actions);
  const actions = (flatten(toActions(p.actions, panel)) || flatten(toActions(first && first.props.actions, panel)) || [])
    .filter((a) => !["Submenu", "PickDate", "ToggleQuickLook"].includes(a.kind)).slice(0, MOST_ACTIONS);
  if (kind === "Media" && p.media && typeof p.onTogglePlayback === "function") {
    panel.handlers.set("\ntoggle-playback", () => p.onTogglePlayback());
    actions.unshift({ kind: "Plugin", id: "toggle-playback", title: p.media.isPlaying ? "Pause" : "Play", icon: { symbol: p.media.isPlaying ? "pause" : "play" } });
  }
  return { ...data, actions: actions.length ? actions.slice(0, MOST_ACTIONS) : undefined };
}
