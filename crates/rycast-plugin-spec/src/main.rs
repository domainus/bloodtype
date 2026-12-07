//! `cargo run -p rycast-plugin-spec -- --write` regenerates every file derived from
//! `contract.json`; `-- --check` fails if any is stale (run by `scripts/guardrails.sh`).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = match rycast_plugin_spec::codegen::generate(rycast_plugin_spec::CONTRACT_JSON) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("rycast-plugin-spec: contract.json: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut stale = 0;
    for (rel, content) in files {
        let path = root.join(rel);
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        match mode.as_str() {
            "--write" => {
                if current != content {
                    if let Some(dir) = path.parent() {
                        std::fs::create_dir_all(dir).ok();
                    }
                    if let Err(e) = std::fs::write(&path, content) {
                        eprintln!("rycast-plugin-spec: write {rel}: {e}");
                        return ExitCode::FAILURE;
                    }
                    println!("wrote {rel}");
                }
            }
            "--check" => {
                if current != content {
                    eprintln!("stale: {rel} (run `cargo run -p rycast-plugin-spec -- --write`)");
                    stale += 1;
                }
            }
            _ => {
                eprintln!("usage: rycast-plugin-spec --write | --check");
                return ExitCode::FAILURE;
            }
        }
    }
    if stale > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
