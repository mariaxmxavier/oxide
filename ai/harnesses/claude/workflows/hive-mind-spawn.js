export const meta = {
  name: 'hive-mind-spawn',
  description: 'Run the Ruflo hive-mind pattern: a queen plans worker tasks, workers execute them in parallel, and the queen takes a schema-checked consensus vote on the results.',
}

// Claude workflow for Ruflo `hive-mind spawn <objective>`. Runs as /hive-mind-spawn.
// args: { objective: string, maxWorkers?: number, voters?: number }. The queen plans the work, the
// workers run in parallel, and an odd number of voters approves or rejects the combined result by
// majority. Ruflo's session lifecycle (init, status, resume, stop) is not modeled here; see
// ai/harnesses/codex/ruflo-workflow-map.md.

const objective = args?.objective
if (!objective) {
  log('Pass args.objective: the goal for the hive.')
  return null
}
const maxWorkers = args?.maxWorkers ?? 5
const voterCount = args?.voters ?? 3

phase('Queen plans')
const plan = await agent(
  `You are the queen of a hive. Split this objective into at most ${maxWorkers} independent worker tasks. ` +
    `Each task must be self-contained and name the files it may touch. Objective: ${objective}`,
  {
    label: 'queen',
    schema: {
      type: 'object',
      required: ['tasks'],
      properties: {
        tasks: {
          type: 'array',
          items: {
            type: 'object',
            required: ['id', 'brief'],
            properties: { id: { type: 'string' }, brief: { type: 'string' } },
          },
        },
      },
    },
  },
)
if (!plan) return null

phase('Workers')
const reports = (await pipeline(plan.tasks.slice(0, maxWorkers), task =>
  agent(
    `You are a worker in a hive pursuing: ${objective}\nYour task: ${task.brief}\n` +
      'Do the work, touch only the files your task names, and report what you changed and what you verified.',
    { label: task.id },
  ),
)).filter(Boolean)

phase('Consensus')
const ballots = (await pipeline(Array.from({ length: voterCount }, (_, i) => `voter-${i + 1}`), voter =>
  agent(
    `Review the combined worker reports for the objective "${objective}" and vote on whether the result meets it.\n\n` +
      reports.join('\n\n---\n\n'),
    {
      label: voter,
      schema: {
        type: 'object',
        required: ['vote', 'reason'],
        properties: {
          vote: { type: 'string', enum: ['approve', 'reject'] },
          reason: { type: 'string' },
        },
      },
    },
  ),
)).filter(Boolean)

const approvals = ballots.filter(ballot => ballot.vote === 'approve').length
const decided = approvals * 2 > voterCount
return {
  objective,
  approved: decided,
  approvals,
  votes: ballots.length,
  reports,
}
