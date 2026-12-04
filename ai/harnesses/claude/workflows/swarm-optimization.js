export const meta = {
  name: 'swarm-optimization',
  description: 'Run the Ruflo optimization swarm strategy: parallel agents profile and propose measured performance changes, then a verifier confirms each one.',
}

// Claude workflow for Ruflo `swarm <target> --strategy optimization`. Runs as /swarm-optimization.
// args: { target: string }. One profiler measures the target and lists hotspots; each hotspot then
// gets an optimizer and a verifier. A change counts only when the verifier re-measures it.
// Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const target = args?.target
if (!target) {
  log('Pass args.target: the code path or service to optimize.')
  return null
}

phase('Profile')
const profile = await agent(
  `Measure the performance of ${target} with the project's own benchmark or profiler. Do not change code. ` +
    'List the hotspots by measured cost, with the command used and the baseline numbers.',
  {
    label: 'profile',
    schema: {
      type: 'object',
      required: ['baseline', 'hotspots'],
      properties: {
        baseline: { type: 'string' },
        hotspots: {
          type: 'array',
          items: {
            type: 'object',
            required: ['location', 'cost'],
            properties: { location: { type: 'string' }, cost: { type: 'string' } },
          },
        },
      },
    },
  },
)
if (!profile) return null

phase('Optimize and verify')
const outcomes = await pipeline(profile.hotspots.slice(0, 8), async hotspot => {
  const change = await agent(
    `Propose and apply one change to ${hotspot.location} that lowers its measured cost (${hotspot.cost}). ` +
      'Keep the change minimal and behavior-preserving. Describe the change and the files it touched.',
    { label: `optimize ${hotspot.location}` },
  )
  if (!change) return null
  return agent(
    `Re-measure ${target} after this change and compare with the baseline ${profile.baseline}. ` +
      'Report "confirmed" only if the measured cost fell and the tests still pass; otherwise report "reverted" ' +
      'and revert the change.\n\n' +
      `Change: ${change}`,
    { label: `verify ${hotspot.location}` },
  )
})

return outcomes.filter(Boolean)
