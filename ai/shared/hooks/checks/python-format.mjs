/** Format edited Python files using the installed Black executable. */
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { relative } from 'node:path';
import { editedPythonFiles } from '../python-files.mjs';
export const PASS = 'python-format: no Python file reformatted';
export function check(event, { run = spawnSync } = {}) {
  const messages = [];
  for (const file of editedPythonFiles(event)) {
    try {
      const before = readFileSync(file, 'utf8');
      const result = run('black', ['--quiet', file], { cwd: event.cwd, encoding: 'utf8', timeout: 15000, windowsHide: true });
      if (result.error) continue;
      const name = relative(event.cwd, file);
      if (result.status !== 0 && /cannot parse|syntaxerror|invalid syntax/i.test(result.stderr || '')) messages.push(`Black could not format ${name}: ${(result.stderr || '').trim().slice(0, 1000)}`);
      else if (result.status === 0 && before !== readFileSync(file, 'utf8')) messages.push(`Black formatted ${name}.`);
    } catch { /* fail open */ }
  }
  return messages.length ? { context: messages.join('\n').slice(0, 4000) } : null;
}

