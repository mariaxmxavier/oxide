# workflows

Claude Code workflow scripts, each run as `/<name>`. The swarm, hive-mind and SPARC workflows map
the Ruflo commands; the Codex prompts and the list of commands that cannot run on Codex are in
[ruflo-workflow-map.md](../../codex/ruflo-workflow-map.md).


* [hive-mind-spawn.js](hive-mind-spawn.js.md) - Ruflo hive-mind pattern: queen plans, workers run in parallel, consensus vote.
* [sparc-pipeline.js](sparc-pipeline.js.md) - Ruflo SPARC orchestrator in five phases, each feeding the next.
* [sparc-tdd.js](sparc-tdd.js.md) - Ruflo SPARC TDD cycle: failing test, minimal fix, refactor with tests green.
* [swarm-analysis.js](swarm-analysis.js.md) - Ruflo analysis swarm: read-only analysts per scope item, one merged report.
* [swarm-development.js](swarm-development.js.md) - Ruflo development swarm: architect, coder, tester and reviewer in waves.
* [swarm-maintenance.js](swarm-maintenance.js.md) - Ruflo maintenance swarm: backup, test, update and verify, each gated.
* [swarm-optimization.js](swarm-optimization.js.md) - Ruflo optimization swarm: profile, propose, and verify by re-measuring.
* [swarm-research.js](swarm-research.js.md) - Ruflo research swarm: gather and cross-check sources, then synthesize.
* [swarm-testing.js](swarm-testing.js.md) - Ruflo testing swarm: parallel test areas with a failure triager.
