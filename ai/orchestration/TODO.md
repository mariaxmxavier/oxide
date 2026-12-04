---
type: Backlog
title: "Xavier + dotfiles integration TODO"
description: "Remaining work so `dotfiles install` sets up Xavier (Orca + Ruflo) with every Ruflo asset, and `xavier` opens the XAVIER-branded console."
resource: /ai/orchestration/TODO.md
timestamp: 2026-11-29T00:00:00Z
---

<!--
  TODO.md — backlog for joining xavier-cli and dotfiles.
  Goal 1: `dotfiles install` installs Xavier and lays down every Ruflo asset (agents, commands,
          skills, helpers, hooks, MCP, workflows, plugins) from ai/shared/ruflo, wired into Claude
          Code and Codex, working the same as a fresh `ruflo init` in https://github.com/ruvnet/ruflo.
  Goal 2: typing `xavier` (no args) opens the console exactly like
          upstream/ruflo/docs/assets/ruflo-console-tour.gif, branded XAVIER instead of Ruflo.
  Core Xavier work (dispatch, review, GUI, release gate) stays in xavier-cli/TODO-xavier.md.
-->

# Xavier + dotfiles integration TODO

**Superseded.** This backlog describes the former integration plan. Xavier CLI is installed separately from dotfiles.

The active harness branch installs the shared `xavier-orchestration` skill, `xavier-task-worker`
agent, Ruflo MCP launcher, and Xavier SessionStart hook. The launcher prefers the local runtime.
The separate `xavier/b-install` branch contains the upstream asset import experiment. Its
checklist below is historical and does not report what the active harness installs.

Decision (2026-11-29): Ruflo assets live in `ai/shared/ruflo/` and are listed in the harness
manifests. `clean_on_install` may move anything Ruflo or `xavier init` writes outside the manifest
into backups; the next install recreates it from `ai/shared/ruflo/`, so that is accepted.

What exists today:
- **Ruflo MCP (done):** `ai/shared/mcp/ruflo/start.mjs` runs `ruflo mcp start` (the
  `XAVIER_RUFLO_CLI` runtime when set, else `npx -y ruflo@3.80.12`). Claude gets it as the
  `skills/ruflo-mcp` plugin (`.mcp.json`); Codex as `[mcp_servers.ruflo]` plus the `mcp/ruflo` link.
  Tested in `tests/ai/ruflo-mcp.test.ts`; a stdio `initialize` returned `ruflo 3.80.12` through both
  launch forms.
- `xavier init [--apply]` writes only `AGENTS.md`, `CLAUDE.md`, Codex `config.toml` and `ai/.xavier-managed.json`.
- `xavier tui` opens the patched Ruflo console (`out/xavier/ruflo-tui.mjs`); it still says Ruflo
  (64 "RUFLO" strings, 0 "XAVIER"). Bare `xavier` falls through to the Orca CLI.
- None of Ruflo's 108 agents, 168 commands, 42 skills, 42 helpers, 6 hook events, statusline or
  49 plugins are in dotfiles yet. `dot-cli/main.ps1` and `dotfiles install` do not know about xavier-cli.

## A. Vendor the Ruflo assets into `ai/shared/ruflo/`

- [x] A1. Pin the source: read assets from `xavier-cli/upstream/ruflo` at the pinned gitlink
      (`2d4180f`, Ruflo 3.80.12). Record revision and the MIT notice in `ai/shared/ruflo/UPSTREAM.md`.
- [x] A2. Write `scripts/harness/sync-ruflo-assets.ts` (+ `--check`, wired into `bun run check`), like
      `sync-claude-schemas.ts`: copy `.claude/{agents,commands,skills,helpers}`, `statusline.mjs` and
      the plugin manifests into `ai/shared/ruflo/{agents,commands,skills,helpers,plugins}`, rename
      user-visible `ruflo`/`Ruflo` to `xavier`/`Xavier` in names and descriptions only (keep tool and
      MCP IDs the runtime resolves), write a digest manifest.
- [x] A3. Namespace: prefix every vendored item `xavier-` so the 108 agents/168 commands never
      collide with `ai/shared/{agents,skills}`.
- [x] A4. Translate `.claude/settings.json` hooks (PreToolUse, PostToolUse, PreCompact,
      SessionStart, Stop, UserPromptSubmit) into `ai/shared/hooks/inventory.yaml` entries so
      `render-claude-settings` and `render-codex-hooks` emit them. Call the installed Ruflo runtime
      (`XAVIER_RUFLO_CLI`, else pinned npx), never a project `npx`. Fail open when Xavier is absent.
- [x] A5. Ruflo MCP server for Claude and Codex (see "What exists today").
- [ ] A5b. Verify live: after `dotfiles install`, `claude mcp list` shows `plugin:ruflo-mcp:ruflo`
      connected and `codex mcp list` shows `ruflo`. Set `XAVIER_RUFLO_CLI` from B2 so the MCP uses the
      Xavier-bundled runtime instead of npx.
- [x] A6. Workflows: map Ruflo's swarm/hive-mind/SPARC commands to `ai/harnesses/claude/workflows`
      and Codex prompts; list which ones cannot run on Codex.
- [x] A7. Codex parity: render the agents through `render-codex-agents.ts`; skills to `~/.agents/skills`. Decision: `repo-reviewer` stays Claude-only, with no Codex rendering. Codex cannot enforce read-only for it, so the criterion is "each Codex-bound vendored agent"; `tests/ai/agents.test.ts` asserts this exclusion.

## B. Wire into the harness manifests and `dotfiles install`

- [x] B1. List every `ai/shared/ruflo/` item in `ai/harnesses/{claude,codex}/harness.toml`
      (`children` mode per folder). Clean-on-install backups of Ruflo files are accepted (see Decision).
- [ ] B2. Add an install step (`dot-cli/main.ps1` and `dotfiles install`) that clones `xavier-cli` with
      submodules, runs `pnpm install --frozen-lockfile`, `pnpm build:xavier-ruflo`,
      `pnpm build:xavier-console`, `pnpm build:cli`, and exports `XAVIER_RUFLO_CLI`. Skip with a
      clear message when Node 24/pnpm/VS build tools are missing.
- [x] B3. Replace the npm-global shim (`install-xavier-command.ps1`) with a `links.toml` link
      (`~/.local/bin/xavier`) so `dotfiles clean` can repair it and no personal path is committed.
- [ ] B4. One owner for `ai/`: retire `xavier init --apply` for the workstation (the manifest owns it);
      keep `xavier init --project`.
- [x] B5. `harness-doctor`: report missing/drifted Ruflo assets, the MCP server and an unreachable runtime.
- [x] B6. Tests in `tests/ai`: sync `--check` passes, no `TODO(new)`, no secrets/machine paths,
      hooks render for both harnesses, install into an empty temp home produces the full asset set,
      a second install is a no-op.

## C. `xavier` opens the XAVIER console

- [x] C1. In `src/cli/index.ts`, run `runXavierTui` when argv is empty and stdout is a TTY; keep
      Orca subcommands and `--plain`.
- [x] C2. Add `patches/ruflo-console/0003-xavier-branding.patch`: banner/ASCII logo, title bar,
      header, help, status line and page names say XAVIER. Keep the layout, pages, colours,
      keyboard map and animation of `ruflo-console-tour.gif` unchanged.
- [x] C3. `build-console.mjs`: fail the build if a user-visible `RUFLO` string survives
      (allowlist internal IDs); keep the upstream license notice in the bundle.
- [x] C4. Fixed-size PTY captures (80x24 and 160x48) compared frame by frame with the tour GIF, in
      `tests/contracts/xavier/console-tour.test.ts`.
- [x] C5. The vendored Ruflo `statusline.mjs` shows XAVIER.

## D. Prerequisites from xavier-cli/TODO-xavier.md

- [x] D1. Finish and commit the uncommitted dispatch/review fixes (HIGH launch-lease bug first).
- [x] D2. Task 5: wire the console pages to the Xavier RPC.
- [x] D3. Real end-to-end: provider launched through Ruflo dispatch into an Orca PTY.
- [x] D4. Push `xavier/finish-implementation` so B2 can clone it.

## Remaining work (estimate)

| Area | Done | Remaining | Weight |
| --- | --- | --- | --- |
| D. Xavier core (TODO-xavier.md) | ~65% | ~35% | 35% |
| A. Ruflo assets in dotfiles | ~15% (MCP done) | ~85% | 30% |
| B. Install wiring | ~10% | ~90% | 20% |
| C. `xavier` → XAVIER console | ~35% | ~65% | 15% |
| **Total** | **~35%** | **~65%** | |
