# 0002: Codex `[windows] shell_path` local patch

Status: accepted, 2026-12-04

## Context
Codex 0.173.0 hardwires PowerShell as the Windows default session shell (`shell-command/src/shell_detect.rs:359-382`); `user_shell_override` is not reachable from config. PATH ordering is neither sufficient nor safe: no default change, WSL `bash.exe` precedes, and an unresolved `bash` silently becomes `cmd.exe`. Upstream issue openai/codex#16579 proposes `[windows] shell_path` (open, no PR); upstream accepts no external PRs. See `docs/integrations/codex/research.md`.

## Decision
Carry a small local patch series on branch `oxide/sill-shell` over tag `rust-v0.173.0` (`fcff6f63`, matches the installed version): new `WindowsToml.shell_path: Option<PathBuf>`, validated at config load (absolute, existing file, detected as bash, else explicit error, never a fallback), applied at `session.rs` below `user_shell_override`, gating PowerShell-specific tool guidance on shell type, Windows snapshot guard, regenerated config schema, tests. Unset keeps behavior unchanged. The field name matches #16579 for future compatibility.

## Alternatives rejected
PATH-only (model-dependent, silent `cmd.exe` fallback); per-call `shell` argument only; wrapper script named `powershell.exe` (breaks approvals identity); waiting for upstream.

## Consequences
Oxide owns rebasing the series on new tags (674 commits drift at time of writing); upgrades follow the pinned-candidate process. `oxide-shell configure codex` writes the key via toml_edit with a backup. Stock Codex 0.174.0 passed direct Sill smoke checks in restricted-token and MXC modes; selecting the patched session shell remains pending. Approval prefix rules key on exact `shell_path` equality, which the configured path satisfies.

## Version policy (2026-12-04)

- Oxide always uses the latest Codex release. `dependencies/codex/dependency.toml` records `policy = "latest"`.
- `patch_base` names the release tag the patch series is built on (`rust-v0.174.0`). `configure codex` probes the installed CLI by loading an isolated config with a deliberately missing bash path. The expected `windows.shell_path` validation error confirms support; a successful config load means the key was ignored; an explicit unknown-key error also confirms lack of support. Unrelated failures are inconclusive. The probe makes no provider calls and removes its temporary Codex home. Dry runs skip the executable probe. Configuration continues with a warning for unsupported or inconclusive results. A version difference alone does not indicate whether this local patch is present.
- The patch series is rebased per release tag. A rebased candidate becomes the new `patch_base` only after its checks pass.

## Update 2026-12-04: fork location

The Codex fork `github.com/mariaxmxavier/codex` is a separate repository, synced with `openai/codex`. The patch branches `oxide/sill-shell` (base `rust-v0.173.0`) and `oxide/sill-shell-0.174.0` live there. Nothing is pushed or PR'd to `openai/codex`.

- 2026-12-04: the active patch branch is `oxide/sill-shell-0.174.0` (base `rust-v0.174.0`, commit `149d7406`); `oxide/sill-shell` on 0.173.0 is kept for history.
