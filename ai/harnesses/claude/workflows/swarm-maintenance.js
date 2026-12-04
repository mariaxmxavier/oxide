export const meta = {
  name: 'swarm-maintenance',
  description: 'Run the Ruflo maintenance swarm strategy as a sequential pipeline: backup, test, update and verify, each step gated on the previous one.',
}

// Claude workflow for Ruflo `swarm <task> --strategy maintenance`. Runs as /swarm-maintenance.
// args: { task: string }, for example "update dependencies". The four steps run one after another;
// a step that does not report ok stops the run, so later steps never act on a failed backup or test.
// Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const task = args?.task
if (!task) {
  log('Pass args.task: the maintenance task, for example "update dependencies".')
  return null
}

const STEPS = [
  ['backup', 'Record the current state so it can be restored: a git ref or a copy of the files the task touches. Do not change the code.'],
  ['test', 'Run the project test suite and record the baseline result before any change.'],
  ['update', 'Make the change the task asks for. Keep the diff limited to that change.'],
  ['verify', 'Run the test suite again and compare with the baseline. Report any new failure.'],
]
const STEP_SCHEMA = {
  type: 'object',
  required: ['ok', 'summary'],
  properties: { ok: { type: 'boolean' }, summary: { type: 'string' } },
}

const done = []
for (const [name, instruction] of STEPS) {
  phase(name)
  const result = await agent(
    `Maintenance task: ${task}\nStep: ${name}. ${instruction}\n` +
      `Earlier steps: ${done.map(d => `${d.name}: ${d.summary}`).join(' | ') || '(none)'}\n` +
      'Set ok to false when this step did not succeed.',
    { label: name, schema: STEP_SCHEMA },
  )
  if (!result) {
    log(`Stopped at ${name}: the step returned no result.`)
    return done
  }
  done.push({ name, ...result })
  if (!result.ok) {
    log(`Stopped at ${name}: ${result.summary}`)
    return done
  }
}

return done
