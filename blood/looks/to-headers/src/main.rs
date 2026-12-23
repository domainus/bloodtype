//! What `ui`'s hosts draw a theme's looks with, as C headers: `copy.wgsl` and rune-fx's shaders
//! (`fx/`) as they are for Linux, and naga's Metal of them for macOS. Run from `blood/`:
//! `cargo run --manifest-path looks/to-headers/Cargo.toml -- looks looks/host`.
#![forbid(unsafe_code)]

use naga::back::msl;

/// rune-fx's shaders in the order `bloodtype.fx`'s `Kind` numbers them. Themes can't name a motion.
const KINDS: [&str; 8] = ["glow", "pulse", "electric", "fire", "distort", "", "extras", "fill"];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, from, out] = &args[..] else { panic!("usage: to-headers LOOKS_DIR OUT_DIR") };
    let read = |name: &str| std::fs::read_to_string(format!("{from}/{name}.wgsl")).unwrap_or_else(|e| panic!("{name}: {e}"));
    let copy = read("copy");
    let shared = format!("{}\n{}\n", read("fx/clip"), read("fx/common"));
    let fx: Vec<Option<String>> = KINDS.iter().map(|k| (!k.is_empty()).then(|| format!("{shared}{}", read(&format!("fx/{k}"))))).collect();
    let mut wgsl = one("bloodtype_copy_wgsl", &copy);
    wgsl += &many("bloodtype_fx_wgsl", &fx);
    write(&format!("{out}/looks_wgsl.h"), &wgsl);
    let mut metal = one("bloodtype_copy_msl", &to_metal(&copy, &["copy_vertex", "copy_fragment"], &COPY));
    metal += &many("bloodtype_fx_msl", &fx.iter().map(|f| f.as_ref().map(|f| to_metal(f, &["vs", "fs"], &FX))).collect::<Vec<_>>());
    write(&format!("{out}/looks_msl.h"), &metal);
}

enum Slot {
    Buffer(u8),
    Texture(u8),
    Sampler(u8),
}
use Slot::{Buffer, Sampler, Texture};

/// Where the Metal host binds each thing: group, binding, slot.
const COPY: [(u32, u32, Slot); 3] = [(0, 0, Texture(0)), (0, 1, Sampler(0)), (0, 2, Buffer(0))];
const FX: [(u32, u32, Slot); 8] = [
    (0, 0, Buffer(0)),
    (0, 1, Buffer(1)),
    (0, 2, Buffer(2)),
    (1, 0, Texture(0)),
    (1, 1, Texture(1)),
    (1, 2, Sampler(0)),
    (1, 3, Texture(2)),
    (1, 4, Buffer(3)),
];

fn to_metal(wgsl: &str, entries: &[&str], slots: &[(u32, u32, Slot)]) -> String {
    let module = naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{}", e.emit_to_string(wgsl)));
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).expect("valid WGSL");
    let mut resources = msl::BindingMap::default();
    for (group, binding, slot) in slots {
        let target = match slot {
            Buffer(n) => msl::BindTarget { buffer: Some(*n), ..Default::default() },
            Texture(n) => msl::BindTarget { texture: Some(*n), ..Default::default() },
            Sampler(n) => msl::BindTarget { sampler: Some(msl::BindSamplerTarget::Resource(*n)), ..Default::default() },
        };
        resources.insert(naga::ResourceBinding { group: *group, binding: *binding }, target);
    }
    let resources = msl::EntryPointResources { resources, sizes_buffer: Some(4), ..Default::default() };
    let options = msl::Options {
        lang_version: (2, 4),
        per_entry_point_map: entries.iter().map(|e| (e.to_string(), resources.clone())).collect(),
        fake_missing_bindings: false,
        ..Default::default()
    };
    msl::write_string(&module, &info, &options, &msl::PipelineOptions::default()).expect("Metal").0
}

fn text(source: &str) -> String {
    let mut c = String::new();
    for line in source.lines().filter(|l| !l.trim_start().starts_with("//") && !l.trim().is_empty()) {
        c += &format!("    \"{}\\n\"\n", line.replace('\\', "\\\\").replace('"', "\\\""));
    }
    c
}

fn one(name: &str, source: &str) -> String {
    format!("static const char {name}[] =\n{}    ;\n", text(source))
}

fn many(name: &str, sources: &[Option<String>]) -> String {
    let each: Vec<String> = sources.iter().map(|s| s.as_ref().map_or("    \"\"\n".to_owned(), |s| text(s))).collect();
    format!("static const char *const {name}[{}] = {{\n{}}};\n", sources.len(), each.iter().map(|s| format!("{s}    ,\n")).collect::<String>())
}

fn write(path: &str, body: &str) {
    std::fs::write(path, format!("// Written by blood/looks/to-headers. Don't edit.\n#pragma once\n{body}")).expect("the header");
}
