// Demo plugin (delete plugins/demo-* to drop the demos): every kind of plugin image in a list,
// a photo grid of picture cells and colour swatches, and images inside detail markdown.
const plugin = require("@bloodtype/plugin");

const RUST = "https://www.rust-lang.org/logos/rust-logo-512x512.png";

module.exports = plugin.defineLauncher((ctx) => {
    /** @type {ViewItem[]} */
    const rows = [
        { id: "glyph", title: "Glyph", subtitle: "a plain string", icon: "🦀" },
        { id: "url", title: "URL", subtitle: "downloaded once and cached", icon: { url: RUST, fallback: "⏳" } },
        { id: "asset", title: "Plugin asset", subtitle: "assets/logo.png", icon: { asset: "assets/logo.png" } },
        { id: "circle", title: "Circle mask", subtitle: "a photo asset, mask: circle", icon: { asset: "assets/photo.jpg", mask: "circle" } },
        { id: "tint", title: "Tinted", subtitle: "a one-colour asset tinted green", icon: { asset: "assets/mono.png", tint: "green" } },
        { id: "swatch", title: "Colour swatch", subtitle: "{ color: 'purple', mask: 'roundedRectangle' }", icon: { color: "purple", mask: "roundedRectangle" } },
        { id: "fileicon", title: "File icon", subtitle: "fileIcon: ~/Downloads", icon: { fileIcon: "~/Downloads", fallback: "📁" } },
        { id: "app", title: "App icon", subtitle: "app: Safari", icon: { app: "Safari", fallback: "🧭" } },
        { id: "fallback", title: "Missing file", subtitle: "falls back to a glyph", icon: { file: "/nope.png", fallback: "⚠️" } },
        { id: "dark", title: "Dark variant", subtitle: "dark: drawn on the dark panel", icon: { glyph: "☀️", dark: { glyph: "🌙", tint: "#ffcc00" } } },
    ];
    ctx.AddView({ id: "list", title: "Demo Image List", icon: { asset: "assets/logo.png" }, render: () => ({ kind: "list", items: rows }) });

    /** @type {Color[]} */
    const colors = ["red", "orange", "yellow", "green", "blue", "purple", "magenta", "#336699", { light: "#000000", dark: "#e0e0e0" }];
    ctx.AddView({
        id: "grid",
        title: "Demo Image Grid",
        icon: "🖼️",
        /** @returns {ViewData} */
        render: () => ({
            kind: "grid",
            columns: 4,
            aspectRatio: "3/2",
            fit: "fill",
            inset: "none",
            sections: [
                {
                    title: "Pictures",
                    items: [
                        { id: "photo", title: "Photo (fill)", icon: { asset: "assets/photo.jpg" } },
                        { id: "logo", title: "Logo asset", icon: { asset: "assets/logo.png" } },
                        { id: "rust", title: "Rust logo URL", icon: { url: RUST, fallback: "⏳" } },
                    ],
                },
                { title: "Colours", subtitle: String(colors.length), items: colors.map((c, i) => ({ id: "c" + i, title: typeof c === "string" ? c : "themed", icon: { color: c } })) },
            ],
        }),
    });

    ctx.AddView({
        id: "detail",
        title: "Demo Image Detail",
        icon: "📄",
        render: () => ({
            kind: "detail",
            metadata: [
                { title: "Title", text: "Images in markdown" },
                { title: "Width", text: "240px" },
                { title: "Height", text: "135px" },
                { title: "Format", text: "JPEG" },
                { type: "separator" },
                { title: "Source", text: "Demo Images", icon: { asset: "assets/logo.png" } },
            ],
            markdown: `# Images in markdown\n\nA plugin asset, sized:\n![logo](asset:assets/logo.png?w=64&h=64)\n\nA photo asset:\n\n![photo](asset:assets/photo.jpg?w=240&h=135)\n\nA URL:\n\n![rust](${RUST}?w=64&h=64)\n\nAnd text after it.`,
        }),
    });
});
