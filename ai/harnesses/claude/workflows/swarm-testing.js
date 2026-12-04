export const meta = {
  name: 'swarm-testing',
  description: 'Run the Ruflo testing swarm strategy: parallel agents run and triage independent test areas of an application and report failures with evidence.',
}

// Claude workflow for Ruflo `swarm <target> --strategy testing`. Runs as /swarm-testing.
// args: { target: string, areas: string[] } where areas lists independent test areas (for example
// test directories or packages). One tester per area runs in parallel; one triager groups failures.
// Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const target = args?.target
const areas = args?.areas ?? []
if (!target || areas.length === 0) {
  log('Pass args.target and args.areas: the application under test and its independent test areas.')
  return null
}

phase('Test')
const runs = (await pipeline(areas, area =>
  agent(
    `Run the test suite for ${area} in ${target}. Use the project's own test command; do not invent one. ` +
      'Report the command, its exit code, the pass and fail counts, and the exact text of each failure.',
    {
      label: area,
      schema: {
        type: 'object',
        required: ['command', 'exitCode', 'failures'],
        properties: {
          command: { type: 'string' },
          exitCode: { type: 'number' },
          failures: { type: 'array', items: { type: 'string' } },
        },
      },
    },
  ),
)).filter(Boolean)

phase('Triage')
return agent(
  'Group these test runs by probable root cause. For each group give the failing tests, the evidence and ' +
    'whether it looks like a code, test or environment problem. Say so when a run is missing a result.\n\n' +
    JSON.stringify(runs),
  { label: 'triage' },
)
