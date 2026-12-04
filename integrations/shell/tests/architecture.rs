//! Enforces the layer dependency rule of `oxide-shell` (spec section 3.1).
//!
//! `domain` imports only `std`; `application` imports `domain`, `std` and
//! `thiserror`; `infrastructure` must not import `entrypoints`. `serde`,
//! `serde_json` and `toml_edit` never appear in `domain` or `application`.
//! The rule is checked by scanning every non-comment source line, so both
//! `use` declarations and inline paths such as `serde_json::json!` count.

use std::fs;
use std::path::{Path, PathBuf};

/// A source layer and the path roots it may reference.
struct Layer {
    /// Directory (and sibling `<name>.rs`) under `src/`.
    name: &'static str,
    /// Crate-internal modules the layer may import, besides itself.
    internal: &'static [&'static str],
    /// External crates the layer may reference.
    external: &'static [&'static str],
}

const STD_ROOTS: &[&str] = &["std", "core", "alloc"];

const LAYERS: &[Layer] = &[
    Layer {
        name: "domain",
        internal: &[],
        external: &[],
    },
    Layer {
        name: "application",
        internal: &["domain"],
        external: &["thiserror"],
    },
    Layer {
        name: "infrastructure",
        internal: &["domain", "application"],
        external: &["serde", "serde_json", "thiserror", "toml_edit"],
    },
];

/// Every crate module that may appear after `crate::`.
const MODULES: &[&str] = &["domain", "application", "infrastructure", "entrypoints"];

/// Every external crate that could be referenced by path.
const CRATES: &[&str] = &[
    "serde",
    "serde_json",
    "serde_derive",
    "thiserror",
    "toml_edit",
];

/// Module names that are banned because they carry no single responsibility.
const BANNED_MODULE_NAMES: &[&str] = &["utils", "util", "helpers", "helper", "common", "misc"];

fn source_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// Returns every `.rs` file of a layer: `src/<layer>.rs` and `src/<layer>/**`.
fn layer_files(src: &Path, layer: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let root_file = src.join(format!("{layer}.rs"));
    if root_file.is_file() {
        files.push(root_file);
    }
    collect_rs(&src.join(layer), &mut files);
    files.sort();
    files
}

fn collect_rs(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// Strips `//` comments (including doc comments) from a line.
///
/// String literals containing `//` are rare in this crate; a false positive
/// would only make the check stricter, never hide a violation in code.
fn code_part(line: &str) -> &str {
    line.find("//").map_or(line, |index| &line[..index])
}

/// Returns `true` when `text` contains `word` followed by `::` at an identifier boundary.
fn references_path_root(text: &str, word: &str) -> bool {
    let needle = format!("{word}::");
    text.match_indices(&needle).any(|(index, _)| {
        text[..index].chars().next_back().is_none_or(|previous| {
            !(previous.is_alphanumeric() || previous == '_' || previous == ':')
        })
    })
}

/// Returns the violations in one file's text for `layer`.
fn violations(layer: &Layer, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (number, raw) in text.lines().enumerate() {
        let line = code_part(raw);
        for module in MODULES {
            let allowed = *module == layer.name || layer.internal.contains(module);
            if !allowed && line.contains(&format!("crate::{module}")) {
                found.push(format!("line {}: references crate::{module}", number + 1));
            }
        }
        for external in CRATES {
            if !layer.external.contains(external) && references_path_root(line, external) {
                found.push(format!("line {}: references {external}", number + 1));
            }
        }
        if layer.external.is_empty() && line.contains("derive(") && line.contains("Error") {
            found.push(format!(
                "line {}: derives an external Error macro",
                number + 1
            ));
        }
        if let Some(root) = use_root(line) {
            let permitted = STD_ROOTS.contains(&root)
                || matches!(root, "crate" | "super" | "self")
                || layer.external.contains(&root);
            if !permitted {
                found.push(format!("line {}: use of `{root}`", number + 1));
            }
        }
        if line.contains("crate::{") {
            found.push(format!(
                "line {}: grouped `crate::{{..}}` imports hide the layer; import each path",
                number + 1
            ));
        }
    }
    found
}

/// Returns the first path segment of a `use` declaration on this line.
fn use_root(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("pub use ")
        .or_else(|| trimmed.strip_prefix("pub(crate) use "))
        .or_else(|| trimmed.strip_prefix("use "))?;
    let rest = rest.trim_start_matches("::");
    let end = rest
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

#[test]
fn layers_respect_the_dependency_rule() {
    let src = source_root();
    let mut report = Vec::new();
    for layer in LAYERS {
        let files = layer_files(&src, layer.name);
        assert!(
            !files.is_empty(),
            "layer `{}` has no source files under {}",
            layer.name,
            src.display()
        );
        for file in files {
            let text = fs::read_to_string(&file).unwrap_or_default();
            for violation in violations(layer, &text) {
                report.push(format!("{}: {violation}", file.display()));
            }
        }
    }
    assert!(
        report.is_empty(),
        "layer rule violations:\n{}",
        report.join("\n")
    );
}

#[test]
fn domain_and_application_have_unit_tests_without_os_access() {
    let src = source_root();
    for layer in ["domain", "application"] {
        for file in layer_files(&src, layer) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            for forbidden in ["std::process", "std::fs", "std::net", "std::env::var"] {
                assert!(
                    !text.contains(forbidden),
                    "{} uses {forbidden}; OS access belongs to infrastructure",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn no_catch_all_modules() {
    let src = source_root();
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    for file in files {
        let stem = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        assert!(
            !BANNED_MODULE_NAMES.contains(&stem),
            "{} is a catch-all module; name it after its responsibility",
            file.display()
        );
    }
}

/// Returns `true` when `text` passes the rule for `layer`.
fn clean(layer: &Layer, text: &str) -> bool {
    violations(layer, text).is_empty()
}

#[test]
fn scanner_detects_violations() {
    let domain = &LAYERS[0];
    let application = &LAYERS[1];
    let infrastructure = &LAYERS[2];

    assert!(clean(
        domain,
        "use std::path::Path;\nuse crate::domain::x;\n"
    ));
    assert!(!clean(domain, "use crate::application::ports;"));
    assert!(!clean(domain, "use thiserror::Error;"));
    assert!(!clean(domain, "#[derive(Debug, Error)]"));
    assert!(!clean(domain, "let v = serde_json::json!({});"));

    assert!(clean(
        application,
        "use thiserror::Error;\nuse crate::domain::x;"
    ));
    assert!(!clean(application, "use toml_edit::DocumentMut;"));
    assert!(!clean(application, "    let d: toml_edit::DocumentMut;"));
    assert!(!clean(application, "use serde::Serialize;"));
    assert!(!clean(application, "use crate::infrastructure::x;"));
    assert!(!clean(application, "use crate::{domain, infrastructure};"));

    assert!(clean(infrastructure, "use crate::application::ports::x;"));
    assert!(clean(infrastructure, "let v = serde_json::json!({});"));
    assert!(!clean(infrastructure, "use crate::entrypoints::cli;"));

    assert!(clean(
        domain,
        "//! Never imports `serde` or toml_edit::DocumentMut."
    ));
    assert!(clean(domain, "let x = my_serde::f();"));
}
