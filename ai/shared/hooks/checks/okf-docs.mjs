/**
 * Block the end of a task until written Markdown concepts have OKF frontmatter and their folders are indexed.
 *
 * Event: Stop. Reads transcript_path (the Write tool calls of this session) and cwd.
 * Required for each created file F (repo-relative):
 *   - if F is a Markdown concept, it carries `type` in its own frontmatter
 *   - index.md in every folder from F's folder up to the repository root; the root one also needs
 *     `okf_version` in its frontmatter
 * Returns { deny } listing what is missing, or null. stop_hook_active allows, so a second Stop
 * cannot loop forever when a document cannot be written.
 */
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";

/** systemMessage shown to the user when this check allows the call. */
export const PASS = "okf-docs: written Markdown concepts have OKF frontmatter and folders are indexed";

const MAX_TRANSCRIPT = 16 * 1024 * 1024;
const IGNORED = new Set([".git", "node_modules"]);
const RESERVED = new Set(["index.md", "log.md"]);
const FRONTMATTER = /^---\r?\n([\s\S]*?)\r?\n---/;

export const MESSAGE =
  "Files were created in this task without OKF documentation. Write the documents listed below " +
  "with the okf-docs skill (ai/shared/skills/okf-docs), then finish again.";

/** Repo-relative paths passed to Write during the session, in first-seen order. */
export function writtenPaths(transcript, cwd) {
  const found = new Set();
  for (const line of transcript.split("\n")) {
    if (!line.includes('"tool_use"')) continue;
    let entry;
    try {
      entry = JSON.parse(line);
    } catch {
      continue;
    }
    const content = entry?.message?.content;
    if (!Array.isArray(content)) continue;
    for (const block of content) {
      const file = block?.type === "tool_use" && block.name === "Write" ? block.input?.file_path : null;
      if (typeof file !== "string") continue;
      const rel = relative(cwd, isAbsolute(file) ? file : resolve(cwd, file));
      if (!rel || rel.startsWith("..") || isAbsolute(rel)) continue;
      if (rel.split(sep).some((part) => IGNORED.has(part))) continue;
      found.add(rel.split(sep).join("/"));
    }
  }
  return [...found];
}

function frontmatter(text) {
  const match = FRONTMATTER.exec(text);
  return match ? match[1] : null;
}

/** Problems with one document, or null when it is acceptable. */
function documentProblem(abs, { needsType, needsVersion = false }) {
  if (!existsSync(abs) || !statSync(abs).isFile()) return "missing";
  const block = frontmatter(readFileSync(abs, "utf8"));
  if (needsType && (!block || !/^type:\s*\S/m.test(block))) return "no frontmatter with type";
  if (needsVersion && (!block || !/^okf_version:\s*\S/m.test(block))) return "no okf_version in frontmatter";
  return null;
}

/** Each required document relative to cwd with the reason it fails, empty when all are present. */
export function missingDocs(cwd, paths) {
  const problems = new Map();
  const add = (rel, reason) => problems.set(rel, reason);
  const folders = new Set();

  for (const rel of paths) {
    const name = rel.split("/").pop();
    if (RESERVED.has(name)) continue;
    if (name.endsWith(".md")) {
      const reason = documentProblem(join(cwd, rel), { needsType: true });
      if (reason) add(rel, reason);
    }
    const parts = rel.split("/").slice(0, -1);
    for (let i = parts.length; i >= 0; i--) folders.add(parts.slice(0, i).join("/"));
  }

  for (const folder of folders) {
    const rel = folder ? `${folder}/index.md` : "index.md";
    const reason = documentProblem(join(cwd, rel), { needsType: false, needsVersion: folder === "" });
    if (reason) add(rel, reason);
  }
  return [...problems].map(([path, reason]) => ({ path, reason }));
}

export function check(event) {
  if (event?.hook_event_name !== "Stop" || event.stop_hook_active === true) return null;
  if (typeof event.cwd !== "string" || typeof event.transcript_path !== "string") return null;
  if (!existsSync(event.transcript_path)) return null;
  if (statSync(event.transcript_path).size > MAX_TRANSCRIPT) return null;

  const paths = writtenPaths(readFileSync(event.transcript_path, "utf8"), event.cwd);
  if (paths.length === 0) return null;
  const missing = missingDocs(event.cwd, paths);
  if (missing.length === 0) return null;

  const list = missing.map(({ path, reason }) => `  - ${path} (${reason})`).join("\n");
  return {
    deny:
      `${MESSAGE}\n${list}\n` +
      "Each created Markdown concept needs frontmatter with `type`, `title`, `description` and `resource`; " +
      "non-Markdown files need no sidecar; each folder index.md lists its Markdown concepts as bullets; " +
      "the root index.md carries `okf_version: \"0.3\"`.",
    message: `okf-docs: ${missing.length} OKF document(s) missing`,
  };
}
