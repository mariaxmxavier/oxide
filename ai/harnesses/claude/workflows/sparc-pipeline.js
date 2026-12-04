export const meta = {
  name: 'sparc-pipeline',
  description: 'Run the Ruflo SPARC orchestrator as five phases: specification, pseudocode, architecture, refinement with TDD, and completion, with each phase feeding the next.',
}

// Claude workflow for Ruflo `sparc run sparc <task>`. Runs as /sparc-pipeline.
// args: { task: string }. The five SPARC phases run in order; each phase receives the earlier
// phase outputs. Mode mapping: specification and pseudocode use xavier-spec-pseudocode; architecture
// uses architect; refinement uses tdd, code, debug and optimizer; completion uses integration,
// security review, docs writer and post-deployment monitoring. See ai/harnesses/codex/ruflo-workflow-map.md.

const task = args?.task
if (!task) {
  log('Pass args.task: the system to specify, design and build.')
  return null
}

const PHASES = [
  ['Specification', 'Clarify the objective into functional requirements, edge cases and constraints. Never hard-code environment variables or secrets.'],
  ['Pseudocode', 'Write high-level pseudocode for each requirement, with a named TDD anchor (a test case) for each.'],
  ['Architecture', 'Design the modules and service boundaries. Keep every file under 500 lines and every module testable on its own.'],
  ['Refinement', 'Implement with TDD: write the tests from the anchors first, then the code, then debug and optimize until the tests pass.'],
  ['Completion', 'Integrate the modules, document usage, run a security review of the change and write a post-deployment monitoring plan.'],
]

const outputs = []
for (const [name, instruction] of PHASES) {
  phase(name)
  const output = await agent(
    `SPARC phase: ${name}. Task: ${task}\nInstruction: ${instruction}\n` +
      `Outputs of earlier phases:\n${outputs.map(o => `## ${o.name}\n${o.output}`).join('\n\n') || '(none)'}\n` +
      'Report what this phase produced, with file paths for any file you wrote.',
    { label: name },
  )
  if (!output) {
    log(`Stopped at ${name}: the phase returned no result.`)
    return outputs
  }
  outputs.push({ name, output })
}

return outputs
