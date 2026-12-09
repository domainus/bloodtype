//! Plugin assets: data names a file in the plugin's folder relative to it (`{ asset: "logo.png" }`,
//! `![](asset:logo.png)` in markdown); [`qualify`] prefixes the plugin's id where the data enters
//! the host, so whoever draws it later knows whose folder to look in.

use rune_psychoscript::Data;

/// Rewrites every `asset` field to `<plugin>/<path>`, and every `asset:` link in a `markdown` or
/// `detail` string to `asset:<plugin>/`.
pub fn qualify(data: &mut Data, plugin: &str) {
    match data {
        Data::List(items) => items.iter_mut().for_each(|d| qualify(d, plugin)),
        Data::Map(map) => {
            for (key, value) in map.iter_mut() {
                match (key.as_str(), value) {
                    ("asset", Data::String(path)) => *path = format!("{plugin}/{}", path.trim_start_matches("./")),
                    ("markdown" | "detail", Data::String(md)) => *md = md.replace("](asset:", &format!("](asset:{plugin}/")),
                    (_, value) => qualify(value, plugin),
                }
            }
        }
        _ => {}
    }
}
