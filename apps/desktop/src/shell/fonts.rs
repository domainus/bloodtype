//! The fonts the built-in looks draw with (`crates/rycast-ui/themes/`), bundled so a look draws as
//! designed on any Mac: Latin subsets under the SIL Open Font License (`assets/fonts/OFL.txt`).
//! A theme may name any other family installed on the Mac.

macro_rules! fonts {
    ($($file:literal),* $(,)?) => {
        const FONTS: &[&[u8]] = &[$(include_bytes!(concat!("../../assets/fonts/", $file)),)*];
    };
}

fonts![
    "archivo-black-400-normal.ttf",
    "instrument-serif-400-normal.ttf",
    "instrument-serif-400-italic.ttf",
    "jetbrains-mono-300-normal.ttf",
    "jetbrains-mono-400-normal.ttf",
    "jetbrains-mono-700-normal.ttf",
    "playfair-display-400-normal.ttf",
    "playfair-display-400-italic.ttf",
    "playfair-display-500-normal.ttf",
    "playfair-display-500-italic.ttf",
    "space-grotesk-400-normal.ttf",
    "space-grotesk-500-normal.ttf",
    "space-grotesk-700-normal.ttf",
    "space-mono-400-normal.ttf",
    "space-mono-700-normal.ttf",
];

/// Registers the bundled fonts with Rune (before any window draws).
pub fn register() {
    for bytes in FONTS {
        rune::text::add_font(*bytes);
    }
}
