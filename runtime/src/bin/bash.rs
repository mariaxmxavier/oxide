//! Bash entry point that owns Oxide tracing and launches the Brush interpreter.

fn main() {
    std::process::exit(oxide_runtime::run(false));
}
