# prompts

Codex prompt sources for the Ruflo swarm, hive-mind and SPARC workflows. Each file is the Codex
form of the Claude workflow with the same name in
[`ai/harnesses/claude/workflows/`](../../claude/workflows/index.md). Codex runs the steps in one
session, one after another. The mapping and the list of commands that cannot run on Codex are in
[ruflo-workflow-map.md](../ruflo-workflow-map.md).

* [hive-mind-spawn.md](hive-mind-spawn.md) - Hive-mind queen, workers and three-pass vote, run in one session.
* [sparc-pipeline.md](sparc-pipeline.md) - The five SPARC phases in order.
* [sparc-tdd.md](sparc-tdd.md) - Red, green and refactor cycles per behavior.
* [swarm-analysis.md](swarm-analysis.md) - Read-only analysis of each part, then one merged report.
* [swarm-development.md](swarm-development.md) - Architect, coder, tester and reviewer roles in order.
* [swarm-maintenance.md](swarm-maintenance.md) - Backup, baseline, update and verify, stopping at a failed step.
* [swarm-optimization.md](swarm-optimization.md) - Profile, then one measured change per hotspot.
* [swarm-research.md](swarm-research.md) - Sub-question research, claim verification and a sourced report.
* [swarm-testing.md](swarm-testing.md) - Each test area run with the project's command, failures triaged.
