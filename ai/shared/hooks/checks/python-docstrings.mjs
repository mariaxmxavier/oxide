/** Inspect edited Python files with Python's standard-library AST. */
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { editedPythonFiles } from '../python-files.mjs';
export const PASS = 'python-docstrings: no docstring issues';
export function check(event) {
  const files = editedPythonFiles(event);
  if (!files.length) return null;
  const script = fileURLToPath(new URL('../python-docstrings.py', import.meta.url));
  for (const executable of process.platform === 'win32' ? ['python', 'py'] : ['python3', 'python']) {
    const result = spawnSync(executable, [script, ...files], { cwd: event.cwd, encoding: 'utf8', timeout: 8000, windowsHide: true });
    if (result.error) continue;
    const output = result.stdout?.trim();
    return result.status === 0 && output ? { context: `Python docstring findings:\n${output.slice(0, 4000)}` } : null;
  }
  return null;
}
