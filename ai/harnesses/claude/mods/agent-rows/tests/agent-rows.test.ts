import { expect, mock, test } from 'claude-code/testing'

test('renders model, remaining context and elapsed time in the agent row', async ($, on) => {
  mock.clock(on, { now: 1764399987000 })
  let body = ''
  on('ui.render', { component: 'AgentRow' }, (_, e) => {
    body = e.props.body ?? ''
    return { type: 'Text', props: {}, children: ['engine row'] }
  })
  await $.ui.mount({
    plugin: 'agent-rows', component: 'AgentRow', requestId: 'a', surface: 'terminal',
    viewport: { columns: 120, rows: 30 },
    props: { id: 'a', name: 'reviewer', type: 'code-reviewer', kind: 'local_agent',
      status: 'running', taskStatus: 'running', description: 'Review', label: 'Reading files',
      startTime: 1764399867000, cwd: '/tmp', model: 'claude-sonnet-4-5',
      contextWindowSize: 200000, tokenCount: 30000, tokenSamples: [], hasRow: true,
      rowIds: ['a'], columns: 120, isHidden: false },
  })
  expect(body.replace(/\x1b\[[0-9;]*m/g, '')).toBe('reviewer (code-reviewer) · sonnet-4-5 · ctx 85% · 2m · Reading files')
})
