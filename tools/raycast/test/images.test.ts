// Icons, images and colours, which Blood Type is strict about.
import { beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { attach } from "../runtime/host";
import { Icon, ICON_PREFIX } from "../runtime/icons";
import { ASSETS, Color, toColor, toImage, toMarkdown } from "../runtime/images";
import { REPO } from "../src/contract";

beforeAll(() => attach(null, { id: "x", name: "x", title: "X", owner: "", version: "1.0.0", preferences: [], commands: [], assets: ["logo.png", "logo@dark.png", "plain.png", "art.svg"] }));

test("every icon is one Blood Type bundles", () => {
  const bundled = new Set(readFileSync(join(REPO, "resources/lucide/icons.txt"), "utf8").split("\n").map((l) => l.split("\t")[0]));
  const missing = Object.entries(Icon).filter(([, v]) => !bundled.has(v.slice(ICON_PREFIX.length))).map(([k, v]) => `${k}: ${v}`);
  expect(missing).toEqual([]);
  expect(Object.keys(Icon).length).toBeGreaterThan(400);
});

test("images", () => {
  expect(toImage(Icon.Star)).toEqual({ symbol: "star" });
  expect(toImage({ source: Icon.Star, tintColor: Color.Red })).toEqual({ symbol: "star", tint: "red" });
  expect(toImage("🐙")).toEqual({ glyph: "🐙" });
  expect(toImage("https://example.com/a.png")).toEqual({ url: "https://example.com/a.png" });
  expect(toImage("logo.png")).toEqual({ asset: "assets/logo.png", dark: { asset: "assets/logo@dark.png" } });
  expect(toImage(ASSETS + "/plain.png")).toEqual({ asset: "assets/plain.png" });
  expect(toImage({ source: { light: "plain.png", dark: "logo.png" }, mask: "circle" })).toMatchObject({ asset: "assets/plain.png", dark: { asset: "assets/logo.png" }, mask: "circle" });
  expect(toImage({ fileIcon: "/Applications/Safari.app" })).toEqual({ fileIcon: "/Applications/Safari.app" });
  expect(toImage({ source: "art.svg", fallback: Icon.Circle })).toEqual({ symbol: "circle" });
  expect(toImage("art.svg")).toEqual({ symbol: "image" });
  expect(toImage(null)).toBeUndefined();
});

test("colours", () => {
  expect(toColor(Color.PrimaryText)).toBe("primaryText");
  expect(toColor("#abc")).toBe("#abc");
  expect(toColor("#abcd")).toBe("#aabbccdd");
  expect(toColor("rgb(255, 0, 16)")).toBe("#ff0010");
  expect(toColor({ light: "#000000", dark: Color.Blue, adjustContrast: true })).toEqual({ light: "#000000", dark: "#0a84ff" });
  expect(toColor("not a colour")).toBeUndefined();
});

test("pictures in Markdown", () => {
  expect(toMarkdown("![a](plain.png?raycast-width=20&raycast-height=10) ![b](https://example.com/b.png) [c](https://example.com)"))
    .toBe("![a](asset:assets/plain.png?w=20&h=10) ![b](https://example.com/b.png) [c](https://example.com)");
  expect(toMarkdown(undefined)).toBe("");
});
