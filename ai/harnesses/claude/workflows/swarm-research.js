export const meta = {
  name: 'swarm-research',
  description: 'Run the Ruflo research swarm strategy: parallel agents gather and cross-check sources on one topic, then a synthesizer writes the findings.',
}

// Claude workflow for Ruflo `swarm <topic> --strategy research`. Runs as /swarm-research.
// args: { topic: string, maxAgents?: number }. Researchers run in parallel, verifiers check each
// researcher's claims in parallel, and one writer synthesizes the verified findings.
// Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const topic = args?.topic
if (!topic) {
  log('Pass args.topic: the research question to answer.')
  return null
}
const maxAgents = args?.maxAgents ?? 6

phase('Plan')
const plan = await agent(
  `Split this research topic into at most ${maxAgents} independent sub-questions. Topic: ${topic}`,
  {
    label: 'plan',
    schema: {
      type: 'object',
      required: ['questions'],
      properties: { questions: { type: 'array', items: { type: 'string' } } },
    },
  },
)
if (!plan) return null

phase('Research')
const findings = (await pipeline(plan.questions.slice(0, maxAgents), question =>
  agent(
    `Research this sub-question of the topic "${topic}": ${question}\n` +
      'Return each claim with its source URL or file path, and say which claims you could not source.',
    {
      label: question,
      schema: {
        type: 'object',
        required: ['claims'],
        properties: {
          claims: {
            type: 'array',
            items: {
              type: 'object',
              required: ['claim', 'source'],
              properties: { claim: { type: 'string' }, source: { type: 'string' } },
            },
          },
        },
      },
    },
  ),
)).filter(Boolean)

phase('Verify')
const verified = (await pipeline(findings, finding =>
  agent(
    `Check each claim against its source. Keep only claims the source supports; drop the rest and say why.\n` +
      JSON.stringify(finding.claims),
    { label: 'verify' },
  ),
)).filter(Boolean)

phase('Synthesize')
return agent(
  `Write the findings on "${topic}" from these verified results, in a short report with the sources inline.\n` +
    verified.join('\n\n'),
  { label: 'synthesize' },
)
