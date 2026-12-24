// Raycast's `Image.ImageLike` and `Color.ColorLike` as Blood Type's `Image` and `Color`. Blood
// Type refuses a whole view over one bad image or colour, so what can't be converted is left out.
import { config } from "./host";
import { ICON_PREFIX } from "./icons";

/** The extension's `assets` folder: its real path outside the sandbox, and a name that stands for it inside. */
declare const __rcAssets: string;
export const ASSETS: string = typeof __rcAssets === "string" ? __rcAssets : "raycast-assets:";

export const Color: Record<string, any> = {
  Blue: "raycast-blue", Green: "raycast-green", Magenta: "raycast-magenta", Orange: "raycast-orange", Purple: "raycast-purple",
  Red: "raycast-red", Yellow: "raycast-yellow", PrimaryText: "raycast-primary-text", SecondaryText: "raycast-secondary-text",
};
const NAMES: Record<string, string> = {
  "raycast-blue": "blue", "raycast-green": "green", "raycast-magenta": "magenta", "raycast-orange": "orange", "raycast-purple": "purple",
  "raycast-red": "red", "raycast-yellow": "yellow", "raycast-primary-text": "primaryText", "raycast-secondary-text": "secondaryText",
};
/** A light and dark pair takes only hex. */
const HEX: Record<string, string> = {
  blue: "#0a84ff", green: "#30a46c", magenta: "#d6409f", orange: "#f76b15", purple: "#8e4ec6", red: "#e5484d", yellow: "#e2a336",
  primaryText: "#808080", secondaryText: "#9a9a9a", black: "#000000", white: "#ffffff", gray: "#808080", grey: "#808080",
};

function hex(raw: any): string | undefined {
  if (typeof raw !== "string") return undefined;
  const text = NAMES[raw] || raw.trim();
  if (HEX[text]) return HEX[text];
  if (/^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(text)) return text;
  if (/^#[0-9a-f]{4}$/i.test(text)) return "#" + text.slice(1).split("").map((c) => c + c).join("");
  const rgb = /^rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i.exec(text);
  if (rgb) return "#" + rgb.slice(1, 4).map((n) => Math.min(255, Number(n)).toString(16).padStart(2, "0")).join("");
  return undefined;
}

export function toColor(like: any): any {
  if (!like) return undefined;
  if (typeof like === "string") return NAMES[like] || (Object.values(NAMES).includes(like) ? like : hex(like));
  const light = hex(like.light), dark = hex(like.dark);
  return light && dark ? { light, dark } : light || dark;
}

const PICTURE = /\.(png|jpe?g|gif|webp|ico|svg)$/i;
const UNDRAWN = { symbol: "image" };

/** A picture in the extension's `assets`, with its `@dark` twin when there is one. */
function asset(name: string): any {
  if (!PICTURE.test(name)) return UNDRAWN;
  const dark = name.replace(/(\.[^.]+)$/, "@dark$1");
  const image: any = { asset: "assets/" + name };
  if (config.assets.includes(dark)) image.dark = { asset: "assets/" + dark };
  return image;
}

function fromText(text: string): any {
  const s = text.trim();
  if (!s) return undefined;
  if (s.startsWith(ICON_PREFIX)) return { symbol: s.slice(ICON_PREFIX.length) };
  if (/^https?:\/\//i.test(s)) return { url: s };
  if (s.startsWith(ASSETS)) return asset(s.slice(ASSETS.length).replace(/^\/+/, ""));
  if (s.startsWith("data:")) return s.startsWith("data:image/") ? { url: s } : UNDRAWN;
  if (s.startsWith("file://")) return { file: decodeURIComponent(s.slice(7)) };
  if (s.startsWith("/") || s.startsWith("~/")) return PICTURE.test(s) ? { file: s } : { fileIcon: s };
  if (config.assets.includes(s) || PICTURE.test(s)) return asset(s);
  return { glyph: s };
}

/** `{ source: "url", url }` and its kin: the source's kind named, its value beside it. */
const TAGGED: Record<string, (v: any) => any> = {
  url: (v) => v.url && { url: v.url },
  file: (v) => v.path && { file: v.path },
  symbol: (v) => v.name && { symbol: v.name },
  app: (v) => v.name && { app: v.name },
  extension: (v) => v.path && asset(v.path),
  color: (v) => v.color && { color: toColor(v.color) },
};

export function toImage(like: any): any {
  if (!like) return undefined;
  if (typeof like === "string") return fromText(like);
  if (like.fileIcon) return { fileIcon: String(like.fileIcon) };
  if (like.color && !like.source) {
    const color = toColor(like.color);
    return color && { color };
  }
  const source = like.source;
  const fallback = toImage(like.fallback);
  let image: any;
  if (typeof source === "string") image = (TAGGED[source] && TAGGED[source](like)) || fromText(source);
  else if (source && typeof source === "object") {
    image = fromText(String(source.light || source.dark || ""));
    const dark = source.light && source.dark ? fromText(String(source.dark)) : undefined;
    if (image && dark) image.dark = dark;
  }
  if (!image) return fallback;
  if (image === UNDRAWN && fallback) return fallback;
  image = Object.assign({}, image);
  const tint = toColor(like.tintColor);
  if (tint) image.tint = tint;
  if (like.mask === "circle" || like.mask === "roundedRectangle") image.mask = like.mask;
  if (fallback) image.fallback = fallback;
  return image;
}

/** Pictures named as Raycast names them, in Markdown. */
export function toMarkdown(text: any): string {
  return String(text === null || text === undefined ? "" : text).replace(/!\[([^\]]*)\]\(([^)\s]+)([^)]*)\)/g, (whole, alt, target) => {
    if (String(target).startsWith("data:")) return whole;
    const [address, query] = String(target).split("?");
    const width = /raycast-width=(\d+)/.exec(query || ""), height = /raycast-height=(\d+)/.exec(query || "");
    const size = [width && "w=" + width[1], height && "h=" + height[1]].filter(Boolean).join("&");
    const image = fromText(decodeURIComponent(address));
    if (!image) return whole;
    if (image.asset) return `![${alt}](asset:${image.asset}${size ? "?" + size : ""})`;
    if (image.file) return `![${alt}](file:${image.file}${size ? "?" + size : ""})`;
    if (image.url && size) return `![${alt}](${address}?${size})`;
    return whole;
  });
}
