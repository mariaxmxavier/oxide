---
type: Backlog
title: "Harness TODO"
description: "Open work for the Claude Code and Codex harnesses: selected items not implemented yet and known gaps."
resource: /ai/harnesses/TODO.md
---

<!--
  TODO.md — open work for the Claude Code and Codex harnesses (ai/harnesses/*).
  What it is: the backlog left after the 2026-11-29 harness-defaults session.
  What it does: lists every selected item that is not implemented yet, plus known gaps and
  follow-ups, with enough detail to pick each one up cold. Tick an item and delete it once merged.
-->

# Harness TODO

Status on 2026-11-29: the wave 2 hooks and the Codex configuration schema have been implemented;
the hook implementations and schema candidates have automated tests. Live activation and the
runtime-only checks below remain open. Claude 2.1.332 and Codex rust-v0.172.0 hook schemas have
been prepared and tested in an isolated candidate; they have not been activated in the live homes.

## 1. Hooks (wave 2): implementation and runtime verification

The initial scaffolds were completed. Keep the following requirements as an audit checklist:

- [x] Run `git status ai/shared/hooks ai/harnesses tests/ai` and `bun run check`. Remove or finish any
      half-made check, fixture or `inventory.yaml` entry. Leftover `TODO(new)` markers fail
      `tests/ai/authoring.test.ts`.

Build each hook with `bun run new hook <id> --description ... --event X [--claude M] [--codex M]`
and follow `ai/shared/skills/harness-authoring`. Keep decisions pure (in `checks/`), keep I/O in
adapters, fail open, and give every file a header comment.

### H3: `no-poll-loops` on Codex
- [x] Add `codex: Bash` to its matcher in `ai/shared/hooks/inventory.yaml`.
- [x] Codex on Windows sends **PowerShell**. Also deny `Start-Sleep`/`sleep` inside
      `while`/`do`/`for`/`foreach` loops, and allow a single standalone `Start-Sleep`.
- [x] Add fixtures for POSIX and PowerShell. Mark Codex-only fixtures with `harnesses: [codex]`.

### H8: Python, Black + Google docstrings (hook only)
PostToolUse on file edits. Claude matcher: `Write|Edit` (add `MultiEdit` only if the schema confirms it).
Codex matcher: `apply_patch`; the file paths come from the `*** Add File:` / `*** Update File:` headers.
- [x] `python-format`: run `black --quiet <file>` on each edited `.py`/`.pyi` file inside `cwd`. Black
      reads `[tool.black]` from pyproject. Return context only when the file was reformatted or has
      a syntax error. Do nothing if black is missing.
- [x] `python-docstrings`: check the Google style guide §3.8
      (https://google.github.io/styleguide/pyguide.html) using a stdlib-`ast` Python script:
      - a module docstring;
      - docstrings on public functions and classes;
      - an `Args:` section naming each parameter;
      - `Returns:` or `Yields:`;
      - `Raises:` when the body raises.

      Report findings as context and never deny. Cap the output length.
- [x] Share one helper, "edited python files from event", between the two checks.
- [x] **Follow-up the user asked for:** create a code-writing agent or skill
      (`ai/shared/agents` or `ai/shared/skills`) that teaches Black + Google docstring style, so code
      comes out right the first time.

### H15: desktop notification
- [x] Claude: a `Notification` hook with matchers `permission_prompt|idle_prompt|agent_needs_input|agent_completed`
      (verify the names in the schema). It shows an OS toast:
      - Windows: `powershell.exe` + WinRT `ToastNotificationManager`, no BurntToast;
      - macOS: `osascript`;
      - Linux: `notify-send`.

      Run it detached and fail open. Pass the text through env/argv and never splice it into script source.
- [x] Codex: there is **no** Notification hook event. Wire `notify = [...]` in
      `ai/harnesses/codex/config.toml` to a small adapter in `ai/harnesses/codex/hooks/`. Codex passes
      the payload as one JSON argv arg (`agent-turn-complete`). Resolve `$CODEX_HOME` or `~/.codex`
      without an absolute machine path. Document how this differs from `tui.notifications = true`
      and avoid double toasts.
- [x] Unit-test the event → `{title, body}` step and the per-OS command builder with a mocked spawn.
- [ ] Verify notifications in the live harnesses. Claude's Stop notification reports a response,
      which can precede another Stop hook continuing work; background sessions may also notify.

### H16: compaction snapshot
- [x] `compact-snapshot` (Claude PreCompact): write `{session_id, trigger, custom_instructions, cwd, branch,
      dirty files (capped), last 5 commits, timestamp, transcript_path}` to
      `${CLAUDE_CONFIG_DIR:-~/.claude}/state/compact-snapshots/<sha256-of-session-id>.json` (hashing
      prevents session IDs from becoming paths). Print nothing on
      stdout, because stdout becomes compaction instructions. Prune files older than 7 days.
- [x] `compact-restore` (Claude SessionStart, matcher `compact`): re-inject the snapshot as
      `additionalContext`.
- [x] Codex: PreCompact/PostCompact can't add context. Bind only if Codex SessionStart fires after
      compaction (check the vendored schema). If a snapshot dir is added under `$CODEX_HOME`, add it
      to `[runtime].keep`. Pinned upstream runtime and integration tests confirm root-session
      dispatch; they exclude subagent sessions. Live verification remains pending.

## 2. Home-directory cleanup: not done
- [ ] **C18 plugins:** move `~/.claude/plugins/{cache,marketplaces,installed_plugins.json,known_marketplaces.json}`
      to `~/.claude-backups/<timestamp>/plugins`. Do it with no Claude session running, because sessions
      load plugins. The harness already sets `enabledPlugins: {}`.
- [ ] Decide whether to clear `~/.codex/plugins` too (not requested yet).
- [ ] Reconcile the installed harness after activation approval. Dry-runs show copied settings and
      hook configuration have drifted; preserve live model preferences and Codex trust state, and
      back up replaced files. The linked source files are already installed.
- [ ] After install, trust the hooks in Codex `/hooks`, then check `/hooks`, `/agents`, `/skills` and
      the status line in both tools.

Already done (backups in `~/.claude-backups/20261129T100107`, `~/.codex-backups/20261129T100107`):
`~/.claude/skills` (openspec links + `synced/`), `~/.agents/skills/*` (openspec, find-skills),
`~/.codex/rules/default.rules`.

## 3. Schemas and version drift
- [x] Prepare Claude 2.1.332 and agent SDK 0.3.332 schemas in an isolated candidate.
- [x] Prepare Codex rust-v0.172.0 hook schemas at commit `3d86e43b075adeba2193ec5c22ac92f55afd82e6`
      in an isolated candidate. Only `model-request.command.input` differs in the hook schema set.
- [ ] Obtain consent before activating the tested candidate in the live homes, preserving live model
      preferences and Codex hook trust state.
- [x] Vendor Codex `codex-rs/core/config.schema.json` and add `tests/ai/codex-config.test.ts`, which
      validates `ai/harnesses/codex/config.toml` so a Codex upgrade catches removed keys.
- [ ] The schemastore keybindings schema lags the docs: the `Agents`, `DiffPanel` and `Pane` contexts are
      missing. Re-sync before binding into those contexts.

## 4. Known gaps and follow-ups
- [ ] Verify the `AgentRow` mod interactively after activation, then remove the deprecated
      `subagentStatusLine` fallback if the mod preserves the expected behavior. The mod passes the
      plugin test host and is discoverable in an isolated configuration.
- [ ] Ctrl+F: in fullscreen transcript mode Ctrl+F also pages down. The binding may close the
      transcript instead (Space still pages). Revisit if this gets in the way (`keybindings.md`).
- [ ] `SendMessage` allow rule is kept in `ai/shared/policies/permissions.yaml` as intent but not
      rendered, because the vendored schema rejects the tool name. Render it once the schema accepts it.
- [ ] Permissions for Codex: `permissions.yaml` renders Claude only. Add Codex bindings
      (approval/sandbox rules) when a Codex renderer exists.
- [ ] `plansDirectory` is fixed at `./docs/plans`. Category subfolders (`docs/plans/<category>/`)
      are a manual convention. Add a skill or hook if they should be automatic.
- [ ] Decide whether more shared skills are needed beyond `harness-doctor`, `harness-authoring`,
      `okf-docs`, and `python-style`.
- [ ] Rex session-start hook (from the old dotfiles) was dropped because rex is not installed.
      Re-add it only if Rex comes back.
