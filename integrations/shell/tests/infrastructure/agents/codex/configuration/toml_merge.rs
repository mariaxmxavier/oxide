//! `configure codex` end to end: the `toml_edit` merge of `[windows] shell_path`
//! into a temporary Codex home (spec 3.4).
//!
//! The shell is an empty `bash.exe` stub: `configure codex` validates the path
//! but never executes it. Each test uses its own sandbox under
//! `CARGO_TARGET_TMPDIR`; the real `~/.codex` is never addressed because every
//! run passes `--codex-home` and redirects the profile variables.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const EXISTING: &str = "# Codex configuration (user comment)\n\
model = \"gpt-5\" # inline comment\n\
\n\
[windows]\n\
# sandbox comment\n\
sandbox = \"elevated\"\n\
\n\
[profiles.fast]\n\
model = \"gpt-5-mini\"\n";

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("toml_merge")
            .join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap_or_else(|error| unreachable!("{error}"));
        }
        fs::create_dir_all(root.join("home")).unwrap_or_else(|error| unreachable!("{error}"));
        fs::create_dir_all(root.join("codex")).unwrap_or_else(|error| unreachable!("{error}"));
        Self { root }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn config(&self) -> PathBuf {
        self.path("codex").join("config.toml")
    }

    fn shell(&self, directory: &str) -> PathBuf {
        let shell = self.path(directory).join("bash.exe");
        fs::create_dir_all(self.path(directory)).unwrap_or_else(|error| unreachable!("{error}"));
        fs::write(&shell, b"").unwrap_or_else(|error| unreachable!("{error}"));
        shell
    }

    fn configure(&self, shell: &Path, extra: &[&str]) -> (Option<i32>, Value) {
        let output = Command::new(env!("CARGO_BIN_EXE_oxide-shell"))
            .env("USERPROFILE", self.path("home"))
            .env("HOME", self.path("home"))
            .env_remove("CODEX_HOME")
            .env_remove("SILL_TRACE")
            .args(["configure", "codex", "--shell"])
            .arg(shell)
            .arg("--codex-home")
            .arg(self.path("codex"))
            .arg("--log-dir")
            .arg(self.path("logs"))
            .args(extra)
            .output()
            .unwrap_or_else(|error| unreachable!("{error}"));
        let stdout = String::from_utf8_lossy(&output.stdout);
        let json = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|error| unreachable!("{error}: {stdout}"));
        (output.status.code(), json)
    }

    fn read_config(&self) -> String {
        fs::read_to_string(self.config()).unwrap_or_else(|error| unreachable!("{error}"))
    }

    fn backups(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(self.path("codex"))
            .unwrap_or_else(|error| unreachable!("{error}"))
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("config.toml.oxide-bak-"))
            })
            .collect();
        found.sort();
        found
    }
}

fn shell_path_of(content: &str) -> Option<String> {
    let document: toml_edit::DocumentMut = content
        .parse()
        .unwrap_or_else(|error| unreachable!("{error}"));
    document["windows"]["shell_path"]
        .as_str()
        .map(str::to_owned)
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

#[test]
fn creates_config_with_windows_table_when_absent() {
    let sandbox = Sandbox::new("absent");
    let shell = sandbox.shell("sill");
    let (code, json) = sandbox.configure(&shell, &[]);
    assert_eq!(code, Some(0), "{json}");
    assert_eq!(json["applied"], true);
    assert_eq!(json["backup"], Value::Null);
    assert_eq!(shell_path_of(&sandbox.read_config()), Some(display(&shell)));
    assert_eq!(sandbox.backups(), Vec::<PathBuf>::new());
}

#[test]
fn preserves_comments_and_unrelated_tables_and_backs_up_first() {
    let sandbox = Sandbox::new("preserve");
    fs::write(sandbox.config(), EXISTING).unwrap_or_else(|error| unreachable!("{error}"));
    let shell = sandbox.shell("sill");
    let (code, json) = sandbox.configure(&shell, &[]);
    assert_eq!(code, Some(0), "{json}");
    let merged = sandbox.read_config();
    for kept in EXISTING.lines().filter(|line| !line.is_empty()) {
        assert!(merged.contains(kept), "lost line {kept:?} in:\n{merged}");
    }
    assert_eq!(shell_path_of(&merged), Some(display(&shell)));
    let backups = sandbox.backups();
    assert_eq!(backups.len(), 1);
    assert_eq!(json["backup"], display(&backups[0]));
    assert_eq!(
        fs::read_to_string(&backups[0]).unwrap_or_else(|error| unreachable!("{error}")),
        EXISTING
    );
    assert_eq!(json["diff"].as_array().map(Vec::len), Some(1), "{json}");
}

#[test]
fn second_run_is_idempotent_and_writes_no_new_backup() {
    let sandbox = Sandbox::new("idempotent");
    fs::write(sandbox.config(), EXISTING).unwrap_or_else(|error| unreachable!("{error}"));
    let shell = sandbox.shell("sill");
    let (first_code, _) = sandbox.configure(&shell, &[]);
    assert_eq!(first_code, Some(0));
    let after_first = sandbox.read_config();
    let (code, json) = sandbox.configure(&shell, &[]);
    assert_eq!(code, Some(0));
    assert_eq!(json["changed"], false);
    assert_eq!(json["applied"], false);
    assert_eq!(json["diff"], Value::Array(Vec::new()));
    assert_eq!(sandbox.read_config(), after_first);
    assert_eq!(sandbox.backups().len(), 1);
}

#[test]
fn updates_an_existing_shell_path_and_keeps_every_backup() {
    let sandbox = Sandbox::new("update");
    fs::write(sandbox.config(), EXISTING).unwrap_or_else(|error| unreachable!("{error}"));
    let first = sandbox.shell("first");
    let second = sandbox.shell("second");
    for shell in [&first, &second, &first] {
        let (code, json) = sandbox.configure(shell, &[]);
        assert_eq!(code, Some(0), "{json}");
        assert_eq!(json["applied"], true);
    }
    let (_, json) = sandbox.configure(&second, &["--dry-run"]);
    let diff: Vec<&str> = json["diff"]
        .as_array()
        .map(|lines| lines.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    assert_eq!(diff.len(), 2, "{json}");
    assert!(diff[0].starts_with("-shell_path") && diff[0].contains("first"));
    assert!(diff[1].starts_with("+shell_path") && diff[1].contains("second"));
    let merged = sandbox.read_config();
    assert_eq!(shell_path_of(&merged), Some(display(&first)));
    assert_eq!(merged.matches("shell_path").count(), 1);
    assert_eq!(sandbox.backups().len(), 3, "one backup per applied change");
}

#[test]
fn dry_run_writes_nothing() {
    let sandbox = Sandbox::new("dry-run");
    fs::write(sandbox.config(), EXISTING).unwrap_or_else(|error| unreachable!("{error}"));
    let shell = sandbox.shell("sill");
    let (code, json) = sandbox.configure(&shell, &["--dry-run"]);
    assert_eq!(code, Some(0), "{json}");
    assert_eq!(json["dry_run"], true);
    assert_eq!(json["changed"], true);
    assert_eq!(json["applied"], false);
    assert_eq!(sandbox.read_config(), EXISTING);
    assert_eq!(sandbox.backups(), Vec::<PathBuf>::new());
}

#[test]
fn invalid_existing_config_fails_without_touching_it() {
    for (name, content) in [
        ("invalid-toml", "[windows\nshell_path = 1\n"),
        ("windows-not-table", "windows = \"bash\"\n"),
    ] {
        let sandbox = Sandbox::new(name);
        fs::write(sandbox.config(), content).unwrap_or_else(|error| unreachable!("{error}"));
        let shell = sandbox.shell("sill");
        let (code, json) = sandbox.configure(&shell, &[]);
        assert_eq!(code, Some(1), "{name}: {json}");
        assert_eq!(json["ok"], false);
        assert_eq!(sandbox.read_config(), content, "{name}");
        assert_eq!(sandbox.backups(), Vec::<PathBuf>::new(), "{name}");
    }
}

#[test]
fn codex_rejects_sh_exe() {
    let sandbox = Sandbox::new("sh-exe");
    let shell = sandbox.path("sill").join("sh.exe");
    fs::create_dir_all(sandbox.path("sill")).unwrap_or_else(|error| unreachable!("{error}"));
    fs::write(&shell, b"").unwrap_or_else(|error| unreachable!("{error}"));
    let (code, json) = sandbox.configure(&shell, &[]);
    assert_eq!(code, Some(1));
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("Codex requires bash.exe"),
        "{json}"
    );
    assert!(!sandbox.config().exists());
}
