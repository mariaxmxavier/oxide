//! `ProcessRunner`: runs child processes without a shell and streams their lines.

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

use crate::application::ports::runner::{CommandSpec, RunError, Runner};

/// Runs programs directly (argv, no `cmd.exe`) and reports stdout and stderr lines.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProcessRunner;

impl Runner for ProcessRunner {
    /// Spawns `spec.program` with `spec.args` and streams both output pipes to `on_line`.
    ///
    /// Lines are delivered on the calling thread, in arrival order. Stdin is closed so a
    /// child that prompts reads end-of-file instead of blocking. With `inherit_stdio`, the
    /// child shares this console instead, no lines are delivered, and stdin is not closed.
    ///
    /// # Errors
    /// Returns [`RunError::Spawn`] when the program cannot start or its exit status cannot
    /// be collected. A non-zero exit is `Ok(code)`.
    fn run(&self, spec: &CommandSpec, on_line: &mut dyn FnMut(&str)) -> Result<i32, RunError> {
        let mut command = Command::new(&spec.program);
        command.args(&spec.args).envs(
            spec.env
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        if let Some(cwd) = &spec.cwd {
            command.current_dir(cwd);
        }
        if spec.inherit_stdio {
            command
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
            let mut child = command.spawn().map_err(|error| RunError::Spawn {
                program: spec.program.clone(),
                reason: error.to_string(),
            })?;
            let status = child.wait().map_err(|error| RunError::Spawn {
                program: spec.program.clone(),
                reason: format!("wait failed: {error}"),
            })?;
            return Ok(status.code().unwrap_or(-1));
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| RunError::Spawn {
            program: spec.program.clone(),
            reason: error.to_string(),
        })?;

        let (sender, receiver) = mpsc::channel::<String>();
        let mut readers: Vec<JoinHandle<()>> = Vec::with_capacity(2);
        if let Some(stdout) = child.stdout.take() {
            readers.push(spawn_reader(stdout, sender.clone()));
        }
        if let Some(stderr) = child.stderr.take() {
            readers.push(spawn_reader(stderr, sender.clone()));
        }
        // The receiver ends once both reader threads have dropped their senders.
        drop(sender);
        for line in receiver {
            on_line(&line);
        }
        for reader in readers {
            let _ignored_panic = reader.join();
        }

        let status = child.wait().map_err(|error| RunError::Spawn {
            program: spec.program.clone(),
            reason: format!("wait failed: {error}"),
        })?;
        Ok(status.code().unwrap_or(-1))
    }
}

/// Reads one pipe line by line, sending each line without its terminator.
///
/// Bytes that are not valid UTF-8 are replaced, so a stray byte never stops the stream.
fn spawn_reader<R>(stream: R, sender: Sender<String>) -> JoinHandle<()>
where
    R: Read + Send + 'static,
{
    thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match reader.read_until(b'\n', &mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&buffer);
                    let line = text.trim_end_matches(['\r', '\n']).to_owned();
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    })
}
