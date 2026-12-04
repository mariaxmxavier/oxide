/**
 * Block a file-edit tool that wrote an invalid Mermaid diagram.
 *
 * Event: PostToolUse, matcher claude: Write|Edit, codex: apply_patch. Reads the files the call wrote
 * (edited-files.mjs) and checks every diagram with the mermaid-graph helpers: a whole .mmd/.mermaid
 * file, or each mermaid fence in a .md/.markdown/.mdx file. lint() reports structural problems;
 * for types @vercel/beautiful-mermaid renders, renderProblem() reports renderer errors. A
 * `%% mermaid-skip` comment inside a diagram skips it. Returns { deny, message } or null; any
 * error allows the call. Pure: no writes, no network (the renderer is loaded locally, if installed).
 */
import { readFileSync, realpathSync } from 'node:fs';
import { relative } from 'node:path';
import { editedFiles } from '../edited-files.mjs';
import { RENDERABLE, diagramType, lint, loadRenderer, mermaidBlocks, renderProblem } from '../../skills/mermaid-graph/scripts/mermaid.mjs';

/** systemMessage shown to the user when this check allows the call. */
export const PASS = 'mermaid-validate: no invalid Mermaid diagram written';

const FILES = /\.(?:mmd|mermaid|md|markdown|mdx)$/i;
const MAX_OUTPUT = 4000;

/**
 * Problems in the files a file-edit tool wrote: { deny, message }, or null when every diagram is
 * valid, skipped or not a Mermaid file. `renderer` is the module from loadRenderer(); pass null to
 * skip the render step (tests), or leave it undefined to load the installed renderer.
 */
export async function check(event, { renderer } = {}) {
  try {
    const files = editedFiles(event, FILES);
    if (!files.length) return null;
    const active = renderer === undefined ? await loadRenderer() : renderer;
    const root = realpathSync(event.cwd);
    const findings = [];
    for (const file of files) {
      const name = relative(root, file);
      for (const block of mermaidBlocks(file, readFileSync(file, 'utf8'))) {
        const problems = lint(block.source);
        if (problems.length) {
          for (const { line, message } of problems) findings.push(`${name}:${block.line + line - 1}: ${message}`);
          continue;
        }
        // Only renderable types are sent to the renderer; other valid types would be false positives.
        if (active && RENDERABLE.has(diagramType(block.source))) {
          const problem = await renderProblem(block.source, active);
          if (problem) findings.push(`${name}:${block.line}: renderer error: ${problem.split('\n')[0].slice(0, 300)}`);
        }
      }
    }
    if (!findings.length) return null;
    const deny = [
      'Fix each Mermaid problem below (see the mermaid-graph skill), or add a `%% mermaid-skip` comment inside a diagram that is intentionally not valid Mermaid.',
      ...findings,
    ].join('\n').slice(0, MAX_OUTPUT);
    return { deny, message: `mermaid-validate: ${findings.length} Mermaid problem(s) found` };
  } catch {
    return null;
  }
}
