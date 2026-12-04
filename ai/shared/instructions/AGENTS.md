---
type: Instructions
title: "Repository Operating Manual"
description: "This file is the portable baseline for working in a repository with AI agents."
resource: /ai/shared/instructions/AGENTS.md
---

# Repository Operating Manual

This file is the portable baseline for working in a repository with AI agents. Follow the repository's own `AGENTS.md`, contributor guide, and architecture decisions when they add project-specific detail. If instructions conflict, follow the more local instruction unless it conflicts with security or an explicit user request.

## Before changing files

- Read the nearest `AGENTS.md`, the relevant code, and the commands the repository already uses.
- Check the current branch and working tree. Keep existing user changes. Do not reset, clean, or overwrite files you did not create.
- Identify the smallest change that satisfies the request. Reuse existing services and conventions before adding a new abstraction or dependency.
- Treat generated files, lockfiles, schemas, and checked-in upstream copies according to their documented generation process.
- Do not guess build or test commands. If the repository has not configured one, state that it is pending.

## Architecture and ownership

- Keep business rules independent of the terminal, GUI, model provider, filesystem, and orchestration product. Put those details behind interfaces or adapters already used by the project.
- Keep dependencies pointed inward: domain rules do not import UI or infrastructure; application services coordinate ports; adapters translate between external systems and application concepts; composition roots wire implementations.
- Reuse a repository's existing workspace, process, terminal, credential, and persistence services. Do not create a parallel implementation for a capability the host already owns.
- Keep configuration portable. Never commit API keys, access tokens, private signing keys, personal machine paths, or session transcripts.
- Make destructive actions explicit. Preview file or configuration changes where practical, preserve user edits, and record enough information to recover an interrupted operation.

## Orchestration and workers

Ruflo coordination is optional for repositories that have not enabled it. When enabled, choose one task coordinator as the source of truth for task creation, assignment, dependencies, retry, cancellation, and completion. Clients and workers must not create a competing task queue.

- Create or retrieve the coordinator task before launching a worker. Store a stable request or attempt ID so duplicate client delivery can be recognized.
- Keep task state separate from process state. A running terminal does not prove that a task is complete, and a coordinator outage does not prove that the worker stopped.
- Use the host runtime to create isolated workspaces, start provider processes, and manage PTYs. Persist the mapping between coordinator task, attempt, workspace, and worker.
- If a launch acknowledgement is lost, reconcile by its stable ID before considering another launch. If the result is ambiguous, show that state and require explicit resolution; do not silently start duplicate work.
- Closing a GUI or TUI detaches the client. It must not stop a worker unless the user explicitly chose Stop.
- During coordinator outages, preserve access to existing terminal output and report that orchestration is degraded. Do not silently retry, reassign, or mark work complete.

## Provider and tool use

- Use the provider configured by the user or the repository. Do not switch providers or models solely because another option is available.
- Keep credentials in the provider's established credential store. Pass references or authenticated host capabilities across boundaries, never secret values.
- Use MCP tools only when their declared capability is needed. Validate inputs and outputs at the boundary; do not assume an external tool succeeded because a request was sent.
- Follow installed skills that apply to the task. Read the skill instructions before using its workflow, and do not invoke unrelated skills just because they are available.

## Changes, tests, and review

- For behavior changes, add or update focused tests that express the expected behavior. Include failure, retry, concurrency, and recovery cases when the operation crosses a process or persistence boundary.
- Use the project's standard formatter, linter, type checker, and test runner. Report the commands run and the result. Never claim a check passed if it was skipped or did not complete.
- Review the final diff for accidental changes, secrets, generated artifacts, stale documentation, and conflicts with local edits.
- Tie human approval to the exact diff revision that was reviewed. Any later change invalidates that approval.
- Do not commit, push, merge, publish, or deploy unless the user or repository workflow authorizes that action. A review decision is not permission to perform those actions.

## Upstream maintenance

Keep upstream versions reproducible with immutable revisions and lockfiles. "Latest" means the newest candidate that passed the repository's required compatibility and behavior checks, not an unverified branch head.

- Check upstream changes on the documented schedule and when requested. Resolve branch names to immutable revisions.
- Prepare upgrades in an isolated candidate. Test each upstream change independently where possible, then test the combined versions and the repository's protected behavior contracts.
- Preserve local patches, licenses, notices, user configuration, and the last verified release. Do not let an automated upgrade rewrite tests to conceal a behavior regression.
- Show the changed components, revisions, and validation state. Ask for consent before activation; a check or a preparation step must not replace the running installation.
- On failed validation, keep the installed version intact and leave a clear report that can be reviewed or retried.

## Project-specific commands

The repository owns its build, type-check, test, and review commands. Record them in the project-level `AGENTS.md` and keep them current when scripts change. If a command cannot run because a tool, credential, service, or provider is missing, record exactly what is missing and the remaining validation gap.
