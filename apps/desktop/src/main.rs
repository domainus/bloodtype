//! The `rycast` binary: `rycast <command>` drives the running app (`rycast_control`); with no
//! command, everything lives in the `rycast_desktop` library.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = rycast_control::main(&args, rycast_desktop::VERSION) {
        std::process::exit(code);
    }
    rycast_desktop::run();
}
