//! `look.wgsl` as two C headers: the WGSL itself for the Linux host, and naga's Metal of it.
#![forbid(unsafe_code)]

use naga::back::msl;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, source, out] = &args[..] else { panic!("usage: look-to-headers look.wgsl OUT_DIR") };
    let wgsl = std::fs::read_to_string(source).expect("the source");
    let module = naga::front::wgsl::parse_str(&wgsl).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&wgsl)));
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .expect("valid WGSL");
    // Buffer, texture and sampler 0, each of its own kind, as the Metal host binds them.
    let mut slots = msl::BindingMap::default();
    let at = |binding| naga::ResourceBinding { group: 0, binding };
    slots.insert(at(0), msl::BindTarget { buffer: Some(0), ..Default::default() });
    slots.insert(at(1), msl::BindTarget { texture: Some(0), ..Default::default() });
    slots.insert(at(2), msl::BindTarget { sampler: Some(msl::BindSamplerTarget::Resource(0)), ..Default::default() });
    let resources = msl::EntryPointResources { resources: slots, ..Default::default() };
    let options = msl::Options {
        lang_version: (2, 4),
        per_entry_point_map: ["look_vertex", "look_fragment"].into_iter().map(|e| (e.to_string(), resources.clone())).collect(),
        fake_missing_bindings: false,
        ..Default::default()
    };
    let (metal, _) = msl::write_string(&module, &info, &options, &msl::PipelineOptions::default()).expect("Metal");
    write(&format!("{out}/look_wgsl.h"), "rycast_look_wgsl", &wgsl);
    write(&format!("{out}/look_msl.h"), "rycast_look_msl", &metal);
}

fn write(path: &str, name: &str, text: &str) {
    let mut c = format!("// Written by Rycast's blood/looks/to-headers from look.wgsl. Don't edit.\nstatic const char {name}[] =\n");
    for line in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
        c += &format!("    \"{}\\n\"\n", line.replace('\\', "\\\\").replace('"', "\\\""));
    }
    std::fs::write(path, c + "    ;\n").expect("the header");
}
