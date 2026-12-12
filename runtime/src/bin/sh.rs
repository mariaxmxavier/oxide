//! POSIX shell entry point backed by the Oxide Brush launcher.

fn main() {
    std::process::exit(oxide_runtime::run(true));
}
