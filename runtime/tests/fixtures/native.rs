//! Native helper launched by the contract tests.
//!
//! The first argument selects the mode: `record` prints the working directory,
//! `OXIDE_CONTRACT_ENV` and every following argument as NUL-terminated fields;
//! `wait` writes its PID to `native.pid` and sleeps so tests can exercise
//! timed-out process-tree cleanup.

use std::io::{self, Write};

fn main() -> io::Result<()> {
    if std::env::current_exe()?
        .file_stem()
        .is_some_and(|name| name.eq_ignore_ascii_case("rtk"))
    {
        return run_rtk_proxy();
    }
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
        Some("plain") => {
            let output = arguments.collect::<Vec<_>>().join(" ");
            io::stdout().write_all(output.as_bytes())?;
            Ok(())
        }
        Some("stdin") => {
            io::copy(&mut io::stdin(), &mut io::stdout())?;
            Ok(())
        }
        Some("stderr") => {
            io::stderr().write_all(b"helper stderr\n")?;
            Ok(())
        }
        Some("exit") => {
            let code = arguments
                .next()
                .and_then(|value| value.parse::<i32>().ok())
                .unwrap_or(1);
            std::process::exit(code);
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected `record` or `wait` as the first argument",
        )),
    }
}

fn run_rtk_proxy() -> io::Result<()> {
    if let Some(marker) = std::env::var_os("OXIDE_RTK_MARKER") {
        std::fs::write(marker, b"rtk\n")?;
    }
    let mut arguments = std::env::args_os().skip(1);
    let executable = arguments
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing wrapped executable"))?;
    let status = std::process::Command::new(executable)
        .args(arguments)
        .status()?;
    std::process::exit(status.code().unwrap_or(1));
}
