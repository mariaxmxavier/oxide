---
type: Reference
title: "Ruflo swarm, hive-mind and SPARC on Claude and Codex"
description: "Maps each Ruflo swarm, hive-mind and SPARC command to a Claude workflow and a Codex prompt, and lists which commands cannot run on Codex and why."
resource: /ai/harnesses/codex/ruflo-workflow-map.md
timestamp: 2026-11-29T00:00:00Z
---

# Ruflo swarm, hive-mind and SPARC on Claude and Codex

This is the map from the Ruflo command docs in
[`ai/shared/ruflo/commands/`](../../shared/ruflo/commands/index.md) (the `swarm`, `hive-mind` and
`sparc` groups) to two harness bindings: a Claude workflow script and a Codex prompt. Claude workflows
live in [`ai/harnesses/claude/workflows/`](../claude/workflows/index.md). Codex prompts live in
[`prompts/`](prompts/index.md). The Claude workflow standard is in the harness-authoring skill,
[`references/workflows.md`](../../shared/skills/harness-authoring/references/workflows.md).

The Ruflo command docs are mostly usage stubs. Where a row says "docs only", the behavior is taken from
the usage text, not from a run.

## Why Codex cannot run the Claude workflows

A Claude workflow is a script that Claude Code runs. It calls `agent`, `pipeline`, `parallel`, `phase`,
`log` and `args`, and each `agent` call starts a subagent. Codex has no equivalent runtime. The
workflow standard states this, and the Codex binding is a prompt instead.

A Codex prompt runs the same steps one after another in one session. Compared with the Claude
workflow, it loses:

- parallel fan-out: the items of one wave run one at a time;
- schema-gated control flow: a null result or a failed gate stops the run in the script, while the
  prompt relies on the model to follow the stop instruction;
- independent voters and verifiers: the hive-mind passes and the verification steps are passes of one
  model, not separate agents;
- per-agent tool limits: the workflow standard documents only the `schema` and `label` options of the
  `agent` call, so read-only is an instruction in the Claude script too. A Codex custom agent has no
  tool allowlist and no read-only sandbox of its own ([codex README](README.md)), so Codex cannot add
  a tool-level limit.

## Command to binding map

| Ruflo command (source) | Claude workflow | Codex prompt | Codex status |
|---|---|---|---|
| `swarm <objective> --strategy development` (`swarm/xavier-development.md`) | `swarm-development` | `prompts/swarm-development.md` | Sequential approximation |
| `swarm <topic> --strategy research` (`swarm/xavier-research.md`) | `swarm-research` | `prompts/swarm-research.md` | Sequential approximation |
| `swarm <objective> --strategy analysis` (`swarm/xavier-analysis.md`) | `swarm-analysis` | `prompts/swarm-analysis.md` | Sequential approximation; read-only by instruction only |
| `swarm <target> --strategy testing` (`swarm/xavier-testing.md`) | `swarm-testing` | `prompts/swarm-testing.md` | Sequential approximation |
| `swarm <task> --strategy maintenance` (`swarm/xavier-maintenance.md`) | `swarm-maintenance` | `prompts/swarm-maintenance.md` | Same four steps and stop rule |
| `swarm <target> --strategy optimization` (`swarm/xavier-optimization.md`) | `swarm-optimization` | `prompts/swarm-optimization.md` | Sequential approximation |
| `hive-mind spawn <objective>` and `hive-mind-consensus` (`hive-mind/xavier-hive-mind-spawn.md`, `hive-mind/xavier-hive-mind-consensus.md`) | `hive-mind-spawn` (queen, workers, three-voter consensus) | `prompts/hive-mind-spawn.md` | Votes are passes of one model, not agents; consensus algorithm is not modeled |
| `sparc run sparc <task>` and the SPARC orchestrator (`sparc/xavier-sparc.md`) | `sparc-pipeline` | `prompts/sparc-pipeline.md` | Same five phases in order |
| SPARC `tdd` mode (`sparc/xavier-tdd.md`) | `sparc-tdd` | `prompts/sparc-tdd.md` | Same red, green, refactor gates |

The generic `swarm <objective>` command (`swarm/xavier-swarm.md`) names no default strategy, and no
swarm command doc here describes an `auto` selection. The separate `automation/xavier-workflow-select.md`
command is not mapped. The operator picks one of the six strategy workflows.

## Control-plane commands with no workflow

These commands create, inspect or stop Ruflo sessions and swarms. The Claude workflow API in the
standard has no call to start, query or stop another run, so these stay with Ruflo's own state. Their
Codex status is unverified: the docs give only usage stubs, and running them from a Codex shell needs
the Ruflo CLI.

| Command group | Commands | Claude workflow | Codex status |
|---|---|---|---|
| swarm control | `swarm init`, `swarm spawn`, `swarm status`, `swarm monitor`, `swarm strategies`, `swarm modes`, `swarm background`, `swarm analysis` (`swarm/xavier-swarm-*.md`) | none | Unverified (CLI usage stubs) |
| hive-mind lifecycle | `hive-mind init`, `status`, `resume`, `stop`, `sessions`, `metrics`, `memory`, `wizard` (`hive-mind/xavier-hive-mind-*.md`) | none | Unverified (usage stubs) |

## SPARC modes

The SPARC docs list 31 modes under `sparc/`, named `xavier-*` after the Xavier rename. The table gives
the workflow phase that covers each mode. A mode with no phase is not in any workflow; it is still
available as a single request.

| Mode | Covered by | Codex |
|---|---|---|
| `xavier-sparc` (orchestrator) | `sparc-pipeline` (all phases) | `prompts/sparc-pipeline.md` |
| `xavier-spec-pseudocode` | `sparc-pipeline`: Specification, Pseudocode | in `sparc-pipeline` |
| `xavier-architect` | `sparc-pipeline`: Architecture | in `sparc-pipeline` |
| `xavier-tdd` | `sparc-tdd`; `sparc-pipeline`: Refinement | `prompts/sparc-tdd.md` |
| `xavier-code`, `xavier-coder` | `sparc-pipeline`: Refinement | in `sparc-pipeline` |
| `xavier-debug`, `xavier-debugger` | `sparc-pipeline`: Refinement | in `sparc-pipeline` |
| `xavier-optimizer`, `xavier-refinement-optimization-mode` | `sparc-pipeline`: Refinement | in `sparc-pipeline` |
| `xavier-tester` | `sparc-pipeline`: Refinement | in `sparc-pipeline` |
| `xavier-integration` | `sparc-pipeline`: Completion | in `sparc-pipeline` |
| `xavier-security-review` | `sparc-pipeline`: Completion | in `sparc-pipeline` |
| `xavier-reviewer` | `sparc-pipeline`: Completion | in `sparc-pipeline` |
| `xavier-docs-writer`, `xavier-documenter` | `sparc-pipeline`: Completion | in `sparc-pipeline` |
| `xavier-post-deployment-monitoring-mode` | `sparc-pipeline`: Completion | in `sparc-pipeline` |
| `xavier-analyzer` | `swarm-analysis` | `prompts/swarm-analysis.md` |
| `xavier-researcher` | `swarm-research` | `prompts/swarm-research.md` |
| `xavier-orchestrator`, `xavier-swarm-coordinator`, `xavier-workflow-manager` | none: Ruflo orchestration, covered by the swarm and hive-mind rows above | none |
| `xavier-batch-executor`, `xavier-memory-manager`, `xavier-mcp`, `xavier-supabase-admin`, `xavier-devops`, `xavier-designer`, `xavier-innovator`, `xavier-ask`, `xavier-tutorial`, `xavier-sparc-modes` (overview) | none: domain or tool-specific modes, not orchestration | none |

## Commands that cannot run on Codex

Each item is a command or flow that needs a Claude Code feature, or a Ruflo MCP name, that this repository
does not provide to Codex.

1. **`swarm ... --claude` and `hive-mind spawn ... --claude`.** The docs say these open the Claude Code
   CLI with the swarm prompt, or generate Claude Code spawn commands (`swarm/xavier-swarm.md`,
   `hive-mind/xavier-hive-mind-spawn.md`). Their output targets Claude Code, so they cannot run on Codex.
2. **The nine Claude workflow scripts** (`ai/harnesses/claude/workflows/*.js`). They run only in the
   Claude Code workflow runtime. Codex has none, so each Codex prompt is a sequential approximation
   with the losses listed above.
3. **Read-only analysts enforced by a tool limit.** The analysts in `swarm-analysis` are read-only only
   by instruction: the script's prompt says "do not edit files", and its `agent` calls pass no tool
   allowlist. A Codex run has the same instruction-only control, and Codex custom agents have no tool
   allowlist and no per-agent read-only sandbox ([codex README](README.md)), so a Codex run cannot
   enforce read-only at the tool level.
4. **MCP tool names used in the docs.** The Ruflo docs call tools as `mcp__claude-flow__*`, for example
   `swarm_init`, `agent_spawn`, `task_orchestrate` and `sparc_mode`. In this repository the Ruflo server
   is wired for Claude as `mcp__plugin_ruflo-mcp_ruflo__*`, and for Codex as the `ruflo` entry in
   [`config.toml`](config.toml.md) (`mcp/ruflo/start.mjs`). The Codex tool names for that entry are not
   verified here. The session's served Ruflo tools include `swarm_init`, `agent_spawn`,
   `coordination_orchestrate` and `hive-mind_*`, but no `sparc` tool, and no `task_orchestrate`. So the
   SPARC MCP path (`sparc_mode`) cannot be reached on either harness. The `task_orchestrate` path cannot
   be reached as documented.
5. **SPARC through MCP.** Follows from item 4: `mcp__claude-flow__sparc_mode` is documented as the
   preferred path (`sparc/xavier-sparc.md`) and is not served. The CLI fallback
   (`npx claude-flow sparc run <mode>`) is documented, but whether it runs from a Codex shell is not
   verified.
6. **Hive-mind lifecycle and memory commands** (`init`, `resume`, `stop`, `sessions`, `metrics`,
   `memory`, `wizard`). These depend on Ruflo's stored session state. The docs give only usage stubs, so
   their Codex behavior is unverified. They are not known to need Claude Code, but they cannot be claimed
   to run on Codex either.

## Gaps and follow-ups

- The Codex prompts are sources only. No entry in [`harness.toml`](harness.toml.md) installs them into
  `$CODEX_HOME`. Wiring them needs a managed entry and an approval to change `dotfiles codex apply`.
  Codex custom prompts are a different mechanism from the skills the repository shares, and the
  harness-authoring skill says Codex `/prompts` are not shared. A decision is needed on whether these
  prompts should become `ai/shared/skills` commands (`agents/openai.yaml` policy) instead.
- The `ai/harnesses/claude/README.md` Workflows table already lists all nine workflows. A row for each
  is present, so no README follow-up remains.
- The workflows were not run in Claude Code. Discovery as `/swarm-development` and the others is
  unverified until `dotfiles install` and a live `/skills` check.
- No test checks that this map agrees with the workflow and prompt files. The shape of each workflow is
  already tested by `tests/ai/authoring.test.ts`.
