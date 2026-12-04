export const meta = {
  name: 'swarm-development',
  description: 'Run the Ruflo development swarm strategy: specialist agents plan, build, review and test one objective in parallel where they are independent.',
}

// Claude workflow for Ruflo `swarm <objective> --strategy development`. Runs as /swarm-development.
// args: { objective: string, maxAgents?: number }. Roles run in waves (architect, coder, tester,
// reviewer); the items of one wave run in parallel. Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const objective = args?.objective
if (!objective) {
  log('Pass args.objective: the development task to run.')
  return null
}
const maxAgents = args?.maxAgents ?? 5
const ROLES = ['architect', 'coder', 'tester', 'reviewer']

phase('Plan')
const plan = await agent(
  `Split this development objective into at most ${maxAgents} self-contained work items. ` +
    `Each item takes one role: architect, coder, tester or reviewer. Name the files each coder item may touch, ` +
    `so parallel coders do not edit the same file. Objective: ${objective}`,
  {
    label: 'plan',
    schema: {
      type: 'object',
      required: ['items'],
      properties: {
        items: {
          type: 'array',
          items: {
            type: 'object',
            required: ['id', 'role', 'brief'],
            properties: {
              id: { type: 'string' },
              role: { type: 'string', enum: ROLES },
              brief: { type: 'string' },
            },
          },
        },
      },
    },
  },
)
if (!plan) return null
const items = plan.items.slice(0, maxAgents)

let context = ''
const results = []
for (const role of ROLES) {
  const wave = items.filter(item => item.role === role)
  if (wave.length === 0) continue
  phase(role)
  const outputs = await pipeline(wave, item =>
    agent(
      `You are the ${role} on a development team. Objective: ${objective}\n` +
        `Your work item: ${item.brief}\n` +
        `Results from earlier roles:\n${context || '(none yet)'}\n` +
        'Do the work in this repository. Touch only the files your item names. Report the files you changed and what you verified.',
      { label: `${role}: ${item.id}` },
    ),
  )
  for (const output of outputs) if (output) results.push({ role, output })
  context = results.map(r => `[${r.role}] ${r.output}`).join('\n\n').slice(-8000)
}

return results
