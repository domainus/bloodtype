//! `cargo run -p rycast-control -- --write` regenerates `docs/cli.md` from the CLI table;
//! `-- --check` fails if it's stale or the table and the protocol disagree (run by
//! `scripts/guardrails.sh`).

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/cli.md");
    let docs = rycast_control::cli::docs();
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    match mode.as_str() {
        "--write" => {
            if current != docs {
                if let Err(e) = std::fs::write(&path, docs) {
                    eprintln!("rycast-control: write docs/cli.md: {e}");
                    return ExitCode::FAILURE;
                }
                println!("wrote docs/cli.md");
            }
            ExitCode::SUCCESS
        }
        "--check" => {
            let mut problems = rycast_control::cli::check();
            problems.extend(rycast_control::table::check());
            if current != docs {
                problems.push("stale: docs/cli.md (run `cargo run -p rycast-control -- --write`)".into());
            }
            for p in &problems {
                eprintln!("rycast-control: {p}");
            }
            if problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        _ => {
            eprintln!("usage: cargo run -p rycast-control -- --write | --check");
            ExitCode::FAILURE
        }
    }
}
