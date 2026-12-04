/** Resolve the files a file-edit tool just wrote, without permitting paths outside the working directory. */
import { realpathSync, statSync } from 'node:fs';
import { resolve, relative, isAbsolute } from 'node:path';

/**
 * Existing files inside event.cwd that a PostToolUse Write/Edit (Claude) or apply_patch (Codex)
 * call wrote, as real paths, filtered by `accept(path)` on the path as the tool named it.
 */
export function editedFiles(event, filter) {
  const accept = filter instanceof RegExp ? path => filter.test(path) : filter;
  if (event?.hook_event_name !== 'PostToolUse' || typeof event.cwd !== 'string') return [];
  const input = event.tool_input;
  let paths = [];
  if (['Write', 'Edit'].includes(event.tool_name) && typeof input?.file_path === 'string') paths = [input.file_path];
  if (event.tool_name === 'apply_patch') {
    // Codex emits the apply_patch contents as tool_input.command in Pre/PostToolUse.
    const patch = typeof input === 'string' ? input : input?.command ?? input?.patch ?? input?.input;
    if (typeof patch === 'string') paths = [...patch.matchAll(/^\*\*\* (?:(?:Add|Update) File|Move to): (.+)$/gm)].map(m => m[1].trim());
  }
  try {
    const root = realpathSync(event.cwd);
    return [...new Set(paths.flatMap(path => {
      try {
        if (!accept(path)) return [];
        const file = realpathSync(resolve(root, path));
        const rel = relative(root, file);
        if (!rel || rel === '..' || rel.startsWith(`..${process.platform === 'win32' ? '\\' : '/'}`) || isAbsolute(rel) || !statSync(file).isFile()) return [];
        return [file];
      } catch { return []; }
    }))];
  } catch { return []; }
}
