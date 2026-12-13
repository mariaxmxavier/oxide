# Codex on Windows: running shell commands through Oxide bash

Research date: 2026-12-13. Installed Codex: `codex-cli 0.177.4` (npm `@openai/codex`, native binary
`%APPDATA%\npm\node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe`).

Upstream sources were read at tag `rust-v0.177.4` (commit `50c90d2e9294930c2a5ee77eb106498f1e2a096e`) and
checked against `main` at `ef5c0178b76343c8727a907f4ea56066b95fc2a7`. Links below use the tag.

## Answer

- Stock Codex has **no** config key, CLI flag or environment variable that makes the Windows session
  shell a bash executable. This holds for 0.177.4 and for `main` on the research date.
- `[windows] shell_path` comes from **Oxide's own Codex patch**, not from OpenAI. It is on the fork
  branches `mariaxmxavier/codex` `oxide/sill-shell-0.174.0` and `oxide/sill-shell-0.174.0-locked`, which add
  two commits on top of `rust-v0.174.0`. That patch is what `CODEX_PATCH_BASE = "0.174.0"` in
  `integrations/shell/src/domain/agents.rs` refers to.
- Stock Codex accepts `[windows] shell_path` and ignores it. `WindowsToml` has
  `#[schemars(deny_unknown_fields)]`, which affects only the generated JSON schema and not serde. So the
  config loads with exit 0. Oxide's probe (`classify_capability_output`) is therefore correct to report
  "unsupported".
- On stock Codex the only way to get bash is per command. The model passes `"shell": "bash"` (or any
  path ending in `bash`/`bash.exe`) to `exec_command`. Codex then keeps only the shell **type** from that
  value and resolves `bash` through `PATH`. On this workstation `C:\Windows\system32\bash.exe` (WSL)
  comes first on `PATH`, so today that request would run WSL bash, not Oxide bash.
- `CODEX_POWERSHELL_PATH` (added in 0.176.0) is the only shell-selection environment variable. It
  accepts only a `pwsh.exe`/`powershell.exe` image, so it cannot select bash.

## Mechanisms

### 1. Default session shell on Windows (stock Codex): always PowerShell or cmd

| Item | Detail |
|---|---|
| Selection | `default_user_shell()`. On Windows it reads `CODEX_POWERSHELL_PATH`. If that is missing or invalid, it uses `get_shell(PowerShell)` (`which pwsh`, then `C:\Program Files\PowerShell\7\pwsh.exe`, then `which powershell`, then `C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe`). If none is found, it uses `cmd.exe`. |
| Bash possible? | No. Unix reads the passwd shell (`get_user_shell_path`). On Windows that function returns `None`, and `SHELL` is never read. |
| Source | [`codex-rs/shell-command/src/shell_detect.rs` L146-149, L216-240, L291-305, L339-351, L370-376, L418-431](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/shell-command/src/shell_detect.rs#L370-L431) |
| Used by | `Session` start: `user_shell_override.unwrap_or_else(shell::default_user_shell)` [`core/src/session/session.rs` L1653-1656](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/session/session.rs#L1653-L1656). `user_shell_override` is set only by test helpers ([`core/src/test_support.rs` L199-230](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/test_support.rs#L199-L230)). It is not a config key. |
| Verified locally | With a temporary `CODEX_HOME` whose `config.toml` holds `[windows]\nshell_path = 'C:\nonexistent\bash.exe'`, `codex debug prompt-input hi` exits 0 and the environment context shows `<shell>powershell</shell>`. |

### 2. `CODEX_POWERSHELL_PATH` environment variable (Codex >= 0.176.0)

- Syntax: `CODEX_POWERSHELL_PATH=C:\path\to\pwsh.exe`.
- The value is accepted only if it is an absolute drive path whose file name is `pwsh.exe` or
  `powershell.exe`, is not a Store (WindowsApps) PowerShell, and is a valid PE image
  (`is_desktop_powershell_path`, `is_windows_image`). Otherwise Codex silently falls back to normal
  PowerShell discovery. [`shell_detect.rs` L370-431](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/shell-command/src/shell_detect.rs#L370-L431)
- It was introduced in commit `8bd2ff1847`, "Honor `CODEX_POWERSHELL_PATH` when selecting the Windows
  shell (#66491)", on 2026-12-08. It is in `rust-v0.176.0` and later and is not in `rust-v0.175.0`. It is
  not documented in `docs/`.
- The string `CODEX_POWERSHELL_PATH` is present in the installed `codex.exe` (`rg -a -c`).
- **It cannot point at bash.** Renaming Oxide's bash to `pwsh.exe` would make Codex treat it as
  PowerShell and run it as `<exe> -NoProfile -Command <cmd>` ([`core/src/shell.rs` L34-43](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/shell.rs#L34-L43)). Brush does not accept those flags, so this is not viable.

### 3. Model-chosen shell per command: `exec_command` `shell` argument (stock)

- The `exec_command` tool always exposes `"shell": "Shell binary to launch. Defaults to the user's
  default shell."` ([`core/src/tools/handlers/shell_spec.rs` L49-54](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/tools/handlers/shell_spec.rs#L49-L54)).
- If the requested type differs from the session shell, Codex calls
  `get_shell_by_model_provided_path` ([`core/src/tools/handlers/unified_exec.rs` L173-178](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/tools/handlers/unified_exec.rs#L173-L178)).
  That function "Uses the model-provided path only to select a shell type, then discovers its
  executable" ([`shell_detect.rs` L353-358](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/shell-command/src/shell_detect.rs#L353-L358)).
  This behavior has been in place since commit `186b449bc2`, "Resolve model-provided shells by type
  (#39607)", which is in 0.174.0 and later.
- Bash discovery: `which::which("bash")` searches `PATH` in order, then falls back to `/bin/bash` and
  `/usr/bin/bash` ([L216-262](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/shell-command/src/shell_detect.rs#L216-L262)). An absolute path supplied by the model is **not** used.
- Invocation: `[bash, "-lc"|"-c", cmd]` ([`shell.rs` L24-33](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/shell.rs#L24-L33)). `-lc` is used unless `allow_login_shell = false` or `login: false`.
- Current `PATH` order on this workstation (`Get-Command bash -All`):
  1. `C:\Windows\system32\bash.exe` (WSL)
  2. `C:\Users\dudax\.oxide\releases\oxide-0261ed7f69934e21\bin\bash.exe`
  3. `...\WindowsApps\bash.exe`

  Entry 2 is a **stale** release: `install.json` says the active release is `oxide-d826fee3a40194eb`.
  The machine `PATH` always comes before the user `PATH`, so only a per-process `PATH` can put Oxide
  bash ahead of System32.
- Limits: this mechanism depends on the model choosing to pass `shell`. The default session shell,
  hooks and the environment context stay PowerShell. The Windows tool description adds
  PowerShell-specific safety guidance.

### 4. `[windows] shell_path` (Oxide-patched Codex only)

- Syntax:
  ```toml
  [windows]
  shell_path = 'C:\Users\dudax\.oxide\releases\<id>\bin\bash.exe'
  ```
- Patch: `rust-v0.174.0...mariaxmxavier:codex:oxide/sill-shell-0.174.0` is 2 commits ahead and 0 behind:
  - `9ce24ed456` "feat(windows): add [windows] shell_path session shell"
  - `149d740629` "fix(windows): gate shell guidance suppression on configured shell_path"

  Branch heads: `oxide/sill-shell-0.174.0` = `149d740629`, `-locked` = `fe74355ecc`, `oxide/sill-shell` = `c416f91fa0`.
- Behavior in the patch:
  - Adds `WindowsToml.shell_path: Option<PathBuf>`.
  - On Windows, `resolve_windows_shell` rejects a value at config load if it is not absolute, is not an
    existing file, or is not named bash. The error text is `windows.shell_path does not name an existing
    file: ...`, which is what Oxide's probe looks for.
  - `select_session_shell(user_shell_override, config.windows_shell, default_user_shell)` makes it the
    session default.
  - `resolve_model_shell` makes a model `shell: "bash"` reuse the configured executable instead of a
    `PATH` lookup, which could otherwise hit WSL.
  - The PowerShell guidance is dropped from `exec_command` when bash is configured.
  - Docs are added to `docs/config.md` ("Windows session shell").
- Stock support: none. Upstream `WindowsToml` contains only `sandbox` and `allow_mxc`
  ([`codex-rs/config/src/types.rs` L213-219](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/config/src/types.rs#L213-L219)).
  `main` is the same. The installed `codex.exe` does not contain the strings `windows.shell_path` or
  `does not name an existing file`.

### 5. Related keys that do NOT choose the shell

- `zsh_path`: an "Ignored compatibility field" set only in code, not in TOML ([`core/src/config/mod.rs` L1106-1107](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/config/mod.rs#L1106-L1107)).
- `[features] shell_zsh_fork` / `unified_exec_zsh_fork`: legacy, zsh-only.
- `allow_login_shell` (bool, default true): switches between `-lc` and `-c`.
- `[shell_environment_policy]` (`inherit`, `exclude`, `include_only`, `set`, `ignore_default_excludes`,
  `experimental_use_profile`): controls only the child **environment**. It can set `PATH` for spawned
  commands but not for Codex's own `which bash` lookup. That lookup uses the Codex process `PATH`.
- `[features] shell_tool`, `unified_exec`, `shell_snapshot`: switch tools on or off.
- `[windows] sandbox = "elevated"|"unelevated"|"mxc"`, `allow_mxc`: sandbox only. These keys are
  validated: `sandbox = 'bogus'` fails with ``unknown variant `bogus` ... in `windows.sandbox` `` (verified locally).

### 6. Subagents and custom agents

- Docs: https://learn.chatgpt.com/docs/agent-configuration/subagents and
  https://learn.chatgpt.com/codex/config-file/config-reference. These were read only in part (see the
  open questions).
- `[agents]` keys:
  - `enabled`
  - `max_concurrent_threads_per_session` (alias `max_threads`)
  - `default_subagent_model`
  - `default_subagent_reasoning_effort`
  - `interrupt_message`
  - `agents.<name>.config_file`
  - `agents.<name>.description`
- Custom agent files live in `~/.codex/agents/*.toml` or `.codex/agents/*.toml`:
  - Required: `name`, `description`, `developer_instructions`.
  - Optional: `model`, `model_reasoning_effort`, `model_reasoning_summary`, `model_verbosity`,
    `features.*`, `skills.*`.
  - The docs say `sandbox_mode`, `approval_policy`, `model_provider` and `mcp_servers` do not override
    the parent.
  - There is no shell or env field.
- VoltAgent/awesome-codex-subagents example files (for example
  `categories/01-core-development/backend-developer.toml`) use only `name`, `description`, `model`,
  `model_reasoning_effort`, `sandbox_mode` and `developer_instructions`. None of them set a shell or env.
- Shell inheritance (from source): spawned agents use `user_shell_override: None`
  ([`core/src/codex_delegate.rs` L164](https://github.com/openai/codex/blob/rust-v0.177.4/codex-rs/core/src/codex_delegate.rs#L164)),
  so each one runs `default_user_shell()` again. On stock Codex that gives PowerShell. With the patch,
  subagents pick up `[windows] shell_path` from the config they load, because they go through the same
  `select_session_shell`.

## What to change

### Oxide (`oxide-shell configure codex`)

1. Keep the probe. It is correct. The wording should say that stock Codex ignores the key, not that the
   installed Codex "does not support" a feature that OpenAI shipped.
2. To actually use Oxide bash, choose one of these:
   - **(a) Patched Codex.** Rebase `oxide/sill-shell-0.174.0` onto `rust-v0.177.4` and bump
     `CODEX_PATCH_BASE`. Only the touched files can conflict: `session.rs`, `unified_exec.rs`,
     `config/mod.rs`, `spec_plan.rs`. Then build and install that binary. ADR 0002 says the branch is
     local-only.
   - **(b) Upstream.** Propose the patch to openai/codex. The existing `CODEX_POWERSHELL_PATH` change
     (#66491) shows that upstream accepts env-based Windows shell selection.
   - **(c) Stock-Codex partial workaround.**
     - Launch Codex with a process `PATH` that has the active Oxide `bin` directory before
       `C:\Windows\system32`.
     - Tell the model (AGENTS.md / `developer_instructions`) to pass `"shell": "bash"` to
       `exec_command`.
     - Do not write `[windows] shell_path` on stock Codex.
     - Requirement: Brush must accept `-lc <cmd>` and `-c <cmd>`.
3. Fix the `PATH` drift: the user `PATH` names `oxide-0261ed7f69934e21` while the active release is
   `oxide-d826fee3a40194eb`. A stable shim directory (for example `~\.oxide\bin\bash.exe`) would stop
   this from recurring.

### oxcatalyst

- `AGENTS.md` L12 and `docs/hooks.md` L20-21 are accurate.
- `harnesses/shared/hooks-rs/src/installer.rs` `oxide_drift` (L178-190) reports `missing ... [windows]
  shell_path` as drift. On stock Codex that is expected, not drift. Gate the check on Oxide's probe
  result, or on the patched Codex version.
- If option (c) is chosen, add the `"shell": "bash"` instruction to the Codex instruction file that
  oxcatalyst installs, and make the Codex launcher put Oxide's `bin` first on `PATH`.

## Open questions

- `exec_command` with `shell: "bash"` on stock Codex was not run end to end, to avoid a model turn. Still
  unverified:
  - whether the model actually passes the argument reliably;
  - whether the Windows sandbox (elevated or MXC) can launch Oxide bash;
  - whether Brush handles Codex's bash shell-snapshot script (`features.shell_snapshot`).
- The last ~27k characters of the config-reference page were not read. A Windows shell key there is
  unlikely, because the source code has none.
- Whether `oxide/sill-shell` (`c416f91fa0`) is newer than the 0.174.0 branches was not checked.
