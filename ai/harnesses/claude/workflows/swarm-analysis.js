export const meta = {
  name: 'swarm-analysis',
  description: 'Run the Ruflo analysis swarm strategy: parallel agents analyze separate parts of a system and a merge step reports the combined findings.',
}

// Claude workflow for Ruflo `swarm <objective> --strategy analysis`. Runs as /swarm-analysis.
// args: { objective: string, scope: string[] } where scope lists the paths or components to split.
// One analyst per scope item runs in parallel; one reporter merges the findings. Read-only: the
// analysts must not edit files. Mapping: ai/harnesses/codex/ruflo-workflow-map.md.

const objective = args?.objective
const scope = args?.scope ?? []
if (!objective || scope.length === 0) {
  log('Pass args.objective and args.scope: the analysis goal and the paths to split.')
  return null
}

phase('Analyze')
const reports = (await pipeline(scope, part =>
  agent(
    `Analyze ${part} for this objective: ${objective}\n` +
      'Read only; do not edit files. Report each finding with its file and line, a severity, and the evidence.',
    { label: part },
  ),
)).filter(Boolean)

phase('Report')
return agent(
  `Merge these analyses into one report for the objective "${objective}". Remove duplicates, rank the findings ` +
    'by severity and mark any conflicts between analysts.\n\n' +
    reports.join('\n\n---\n\n'),
  { label: 'report' },
)
