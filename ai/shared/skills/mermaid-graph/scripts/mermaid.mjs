/**
 * Mermaid source helpers shared by the mermaid-graph scripts and the mermaid-validate hook.
 *
 * lint() is a pure, dependency-free structural check: it finds what makes Mermaid fail to parse
 * (unknown diagram type, unbalanced blocks or brackets, a message without its `:` text). The
 * renderer, @vercel/beautiful-mermaid, is lenient and renders most broken input, so it cannot be
 * the only check. renderProblem() reports what the renderer itself rejects.
 */

/** Every diagram header Mermaid itself accepts (first word of the diagram). */
export const DIAGRAM_TYPES = new Set([
  "flowchart", "graph", "sequenceDiagram", "classDiagram", "classDiagram-v2", "stateDiagram",
  "stateDiagram-v2", "erDiagram", "journey", "gantt", "pie", "quadrantChart", "requirementDiagram",
  "gitGraph", "C4Context", "C4Container", "C4Component", "C4Dynamic", "C4Deployment", "mindmap",
  "timeline", "zenuml", "sankey-beta", "sankey", "xychart-beta", "xychart", "block-beta", "block",
  "packet-beta", "packet", "kanban", "architecture-beta", "architecture", "radar-beta",
  "treemap-beta", "treemap",
]);

/** Diagram types @vercel/beautiful-mermaid renders to SVG, PNG and terminal text. */
export const RENDERABLE = new Set([
  "flowchart", "graph", "sequenceDiagram", "stateDiagram", "stateDiagram-v2", "classDiagram",
  "classDiagram-v2", "erDiagram",
]);

/** A comment inside a diagram that makes the hook and check.mjs skip it. */
export const SKIP_MARKER = "%% mermaid-skip";

import { realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";

const FENCE = /^([ \t]*)(`{3,}|~{3,})[ \t]*mermaid\b[^\n]*\n([\s\S]*?)^\1\2[ \t]*$/gm;
const SEQUENCE_OPEN = /^(loop|alt|opt|par|critical|break|rect|box)\b/;
const SEQUENCE_ARROW = /^[^:]*?(?:<<)?--?(?:>>|>|x|\))/;
const PAIRS = { "(": ")", "[": "]", "{": "}" };

/** Mermaid blocks in a file: the whole file for .mmd/.mermaid, fenced blocks for Markdown. */
export function mermaidBlocks(path, text) {
  if (/\.(?:mmd|mermaid)$/i.test(path)) return text.trim() ? [{ line: 1, source: text }] : [];
  if (!/\.(?:md|markdown|mdx)$/i.test(path)) return [];
  return [...text.matchAll(FENCE)].map((match) => ({
    line: text.slice(0, match.index).split("\n").length + 1,
    source: match[3],
  }));
}

/** Lines of the diagram body with their 1-based line number, after front matter and directives. */
function statements(source) {
  const lines = source.replace(/\r\n?/g, "\n").split("\n");
  let start = 0;
  while (start < lines.length && !lines[start].trim()) start++;
  if (lines[start]?.trim() === "---") {
    const close = lines.findIndex((line, index) => index > start && line.trim() === "---");
    start = close === -1 ? lines.length : close + 1;
  }
  return lines
    .map((text, index) => ({ line: index + 1, text: text.trim() }))
    .slice(start)
    .filter(({ text }) => text && !text.startsWith("%%"));
}

/** The diagram type word, or undefined for an empty diagram. */
export function diagramType(source) {
  return statements(source)[0]?.text.split(/[\s;]/)[0];
}

/** Remove quoted strings, edge labels and the asymmetric `id>label]` shape before bracket checks. */
function stripLabels(text) {
  return text
    .replace(/"[^"]*"/g, '""')
    .replace(/\|[^|]*\|/g, "")
    .replace(/(^|[\s&>-])[\w.]+>[^\]]*\]/g, "$1N");
}

function bracketProblem(text) {
  const stack = [];
  for (const char of stripLabels(text)) {
    if (PAIRS[char]) stack.push(PAIRS[char]);
    else if (")]}".includes(char) && stack.pop() !== char) return `unexpected \`${char}\``;
  }
  return stack.length ? `\`${stack.at(-1)}\` never closed` : undefined;
}

function lintFlowchart(body, problems) {
  let open = [];
  for (const { line, text } of body) {
    if (/^subgraph\b/.test(text)) open.push(line);
    else if (/^end\s*;?$/.test(text)) {
      if (!open.pop()) problems.push({ line, message: "`end` without a matching `subgraph`" });
    } else if (!/^(classDef|class|style|linkStyle|click|direction|accTitle|accDescr)\b/.test(text)) {
      const problem = bracketProblem(text);
      if (problem) problems.push({ line, message: `unbalanced brackets: ${problem}; quote labels that contain brackets ("...")` });
    }
  }
  for (const line of open) problems.push({ line, message: "`subgraph` without a closing `end`" });
}

function lintSequence(body, problems) {
  const open = [];
  for (const { line, text } of body) {
    if (SEQUENCE_OPEN.test(text)) open.push(line);
    else if (/^end\s*$/.test(text)) {
      if (!open.pop()) problems.push({ line, message: "`end` without a matching loop/alt/opt/par/critical/break/rect/box" });
    } else if (!/^(note|participant|actor|create|destroy|activate|deactivate|autonumber|title|else|and|option|links?|properties|details)\b/i.test(text)
      && SEQUENCE_ARROW.test(text) && !text.includes(":")) {
      problems.push({ line, message: "message without text: write `A->>B: text`" });
    }
  }
  for (const line of open) problems.push({ line, message: "block without a closing `end`" });
}

function lintBraces(body, problems) {
  const open = [];
  for (const { line, text } of body) {
    const stripped = text.replace(/"[^"]*"/g, '""');
    for (const char of stripped) {
      if (char === "{" && !/[|}o]\{|\{[|o]/.test(stripped)) open.push(line);
      else if (char === "}" && !/\}[|o]|[|o]\}/.test(stripped)) {
        if (!open.pop()) problems.push({ line, message: "`}` without a matching `{`" });
      }
    }
  }
  for (const line of open) problems.push({ line, message: "`{` never closed" });
}

function lintEr(body, problems) {
  lintBraces(body, problems);
  for (const { line, text } of body) {
    if (/[|}o][|o]?(?:--|\.\.)[|o][|{o]?/.test(text) && !/\s:\s*\S/.test(` ${text}`)) {
      problems.push({ line, message: "relationship without a label: write `A ||--o{ B : label`" });
    }
  }
}

/**
 * Structural problems in one Mermaid diagram, as { line, message } with lines relative to the
 * source. Empty when the diagram looks parseable or carries the skip marker.
 */
export function lint(source) {
  if (source.includes(SKIP_MARKER)) return [];
  const body = statements(source);
  if (body.length === 0) return [{ line: 1, message: "empty diagram" }];
  const type = diagramType(source);
  if (!DIAGRAM_TYPES.has(type)) {
    return [{ line: body[0].line, message: `unknown diagram type \`${type}\`; start with flowchart, sequenceDiagram, stateDiagram-v2, classDiagram, erDiagram or another Mermaid type` }];
  }
  const problems = [];
  const rest = body.slice(1);
  if (type === "flowchart" || type === "graph") lintFlowchart(rest, problems);
  else if (type === "sequenceDiagram") lintSequence(rest, problems);
  else if (type === "erDiagram") lintEr(rest, problems);
  else if (type.startsWith("stateDiagram") || type.startsWith("classDiagram")) lintBraces(rest, problems);
  return problems.sort((a, b) => a.line - b.line);
}

/** The renderer module, or undefined when it is not installed (callers then skip render checks). */
export async function loadRenderer() {
  try {
    return await import("@vercel/beautiful-mermaid");
  } catch {
    return undefined;
  }
}

/** Source the renderer accepts: Mermaid front matter (`---` ... `---`) removed. */
export function rendererSource(source) {
  const lines = source.replace(/\r\n?/g, "\n").split("\n");
  const start = lines.findIndex((line) => line.trim());
  if (lines[start]?.trim() !== "---") return source;
  const close = lines.findIndex((line, index) => index > start && line.trim() === "---");
  return close === -1 ? source : lines.slice(close + 1).join("\n");
}

/**
 * Why the renderer cannot draw this diagram, or undefined when it renders (or when the renderer
 * is not installed). Types Mermaid accepts but the renderer does not are reported, not errors.
 */
export async function renderProblem(source, renderer) {
  if (source.includes(SKIP_MARKER)) return undefined;
  const type = diagramType(source);
  if (!RENDERABLE.has(type)) return `\`${type}\` is valid Mermaid but @vercel/beautiful-mermaid cannot render it; keep it as a fenced mermaid block or use a supported type`;
  if (!renderer) return undefined;
  try {
    await renderer.renderMermaid(rendererSource(source));
    return undefined;
  } catch (error) {
    return String(error?.message ?? error).trim();
  }
}

/** True when the module at metaUrl is the script node was started with, following links. */
export function isMain(metaUrl) {
  try {
    return Boolean(process.argv[1]) && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(metaUrl));
  } catch {
    return false;
  }
}
