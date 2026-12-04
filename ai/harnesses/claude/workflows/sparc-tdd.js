export const meta = {
  name: 'sparc-tdd',
  description: 'Run the Ruflo SPARC TDD mode: for each behavior, write a failing test, make it pass with minimal code, then refactor while keeping the tests green.',
}

// Claude workflow for Ruflo SPARC `tdd` mode. Runs as /sparc-tdd.
// args: { behaviors: string[] }. Behaviors run one after another, because each cycle edits the same
// code. A cycle stops the run when its test does not fail first, does not pass after the change, or
// the suite is not green after the refactor.
// Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const behaviors = args?.behaviors ?? []
if (behaviors.length === 0) {
  log('Pass args.behaviors: the behaviors to build, one short sentence each.')
  return null
}

const RED = {
  type: 'object',
  required: ['testFile', 'failing'],
  properties: { testFile: { type: 'string' }, failing: { type: 'boolean' } },
}
const GREEN = {
  type: 'object',
  required: ['passing'],
  properties: { passing: { type: 'boolean' } },
}
const REFACTOR = {
  type: 'object',
  required: ['passing'],
  properties: { passing: { type: 'boolean' } },
}

const cycles = []
for (const behavior of behaviors) {
  phase('Red')
  const red = await agent(
    `Write one failing test for this behavior, in the project's test framework: ${behavior}\n` +
      'Run it and confirm it fails for the right reason. Do not write the implementation.',
    { label: `red: ${behavior}`, schema: RED },
  )
  if (!red || !red.failing) {
    cycles.push({ behavior, stopped: 'red', red })
    log(`Stopped at red for "${behavior}": the test did not fail first.`)
    return cycles
  }

  phase('Green')
  const green = await agent(
    `Make the failing test in ${red.testFile} pass for: ${behavior}\n` +
      'Write the smallest code that passes. Do not change the test to make it pass.',
    { label: `green: ${behavior}`, schema: GREEN },
  )
  if (!green || !green.passing) {
    cycles.push({ behavior, stopped: 'green', red, green })
    log(`Stopped at green for "${behavior}": the test still fails.`)
    return cycles
  }

  phase('Refactor')
  const refactor = await agent(
    `Refactor the code for "${behavior}" with the tests green. Keep the public behavior and the test file unchanged. ` +
      'Run the full test suite and report whether it passes.',
    { label: `refactor: ${behavior}`, schema: REFACTOR },
  )
  if (!refactor || !refactor.passing) {
    cycles.push({ behavior, stopped: 'refactor', red, green, refactor })
    log(`Stopped at refactor for "${behavior}": the suite is not green.`)
    return cycles
  }
  cycles.push({ behavior, red, green, refactor })
}

return cycles
