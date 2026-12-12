//! Native helper launched by the contract tests.
//!
//! The first argument selects the mode: `record` prints the working directory,
//! `OXIDE_CONTRACT_ENV` and every following argument as NUL-terminated fields;
//! `wait` writes its PID to `native.pid` and sleeps so tests can exercise
//! timed-out process-tree cleanup.

use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("wait") => {
            std::fs::write("native.pid", std::process::id().to_string())?;
            std::thread::sleep(std::time::Duration::from_secs(30));
            Ok(())
        }
        Some("record") => {
            let mut stdout = io::stdout().lock();
            let cwd = std::env::current_dir()?;
            let env = std::env::var("OXIDE_CONTRACT_ENV").unwrap_or_default();
            for value in std::iter::once(cwd.to_string_lossy().into_owned())
                .chain(std::iter::once(env))
                .chain(arguments)
            {
                stdout.write_all(value.as_bytes())?;
                stdout.write_all(b"\0")?;
            }
            Ok(())
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected `record` or `wait` as the first argument",
        )),
    }
}
