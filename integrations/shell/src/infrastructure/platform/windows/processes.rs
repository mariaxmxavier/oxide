//! Spawns child processes with explicit argv, working directory, environment, and stdin.

use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Raw result of a finished child process.
#[derive(Debug)]
pub struct ProcessOutput {
    /// Captured stdout bytes.
    pub stdout: Vec<u8>,
    /// Captured stderr bytes.
    pub stderr: Vec<u8>,
    /// Exit code, or `None` when the process ended without one.
    pub code: Option<i32>,
    /// Operating-system process id of the spawned program.
    pub pid: u32,
}

/// Runs `program` to completion.
///
/// `env` is added to the inherited environment, then every name in `env_remove`
/// is removed from it. Stdin is written from a helper thread so that a child
/// which never reads its input cannot deadlock the parent. A broken pipe on
/// that write is expected in that case and is ignored.
///
/// # Errors
/// Returns an I/O error when the program cannot be spawned or its output
/// cannot be collected.
pub fn run(
    program: &Path,
    argv: &[String],
    cwd: &Path,
    env: &[(String, String)],
    env_remove: &[String],
    stdin: &[u8],
) -> io::Result<ProcessOutput> {
    let mut command = Command::new(program);
    command.args(argv).current_dir(cwd).envs(
        env.iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );
    for name in env_remove {
        command.env_remove(name);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pipe = child.stdin.take();
    let input = stdin.to_vec();
    let writer = std::thread::spawn(move || {
        if let Some(mut pipe) = pipe {
            pipe.write_all(&input)?;
        }
        Ok::<(), io::Error>(())
    });
    let pid = child.id();
    let output = child.wait_with_output()?;
    let _ignored_broken_pipe = writer.join();
    Ok(ProcessOutput {
        stdout: output.stdout,
        stderr: output.stderr,
        code: output.status.code(),
        pid,
    })
}
