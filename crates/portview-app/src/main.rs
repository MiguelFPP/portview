use std::io::{self, Write};

use portview_app::cli::{self, CliOutcome};
use portview_app::composition;
use portview_core::textsafe::sanitize;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let getenv = |name: &str| std::env::var(name).unwrap_or_default();
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();

    let outcome = cli::dispatch(&args, Some(&getenv), &mut out, &mut err);
    let _ = out.flush();
    let _ = err.flush();

    match outcome {
        CliOutcome::Exit(code) => std::process::exit(code),
        CliOutcome::Launch(context) => {
            if let Err(error) = composition::run_gui(context) {
                let _ = writeln!(err, "portview: {}", sanitize(&error));
                let _ = err.flush();
                std::process::exit(1);
            }
        }
    }
}
