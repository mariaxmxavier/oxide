/**
 * Pure renderer for `subagentStatusLine`, the per-subagent rows in Claude Code's agent panel.
 *
 * Contract (Claude Code 2.1.332; the docs page has no section for it, so it was read from the
 * released CLI): stdin is one JSON object with the base session fields (session_id, cwd, ...),
 * `columns` (row width) and `tasks`, an array of
 *   { id, name, type, agentType, status, description, label, startTime, model, effort,
 *     contextWindowSize, tokenCount, tokenSamples, cwd }.
 * stdout is one JSON object per line, `{"id": <task id>, "content": <row text>}`. A task left out
 * keeps its default row; `content: ""` hides the row. The command runs about every 5 seconds with
 * a 5 second timeout.
 *
 * No I/O: the clock and color switch come in through `options`.
 */
import { renderParts, truncateParts } from "./ansi.mjs";
import { formatElapsed, isNumber, levelColor, remainingFromUsed, shortModelId } from "./format.mjs";

const SEPARATOR = { text: " · ", color: "gray" };

const STATUS = {
  completed: { text: "done", color: "green" },
  failed: { text: "failed", color: "red" },
  killed: { text: "stopped", color: "yellow" },
};

function text(value) {
  return typeof value === "string" && value.trim() ? value.trim().replace(/\s+/g, " ") : undefined;
}

/** startTime is epoch milliseconds; tolerate epoch seconds. */
function startMs(value) {
  if (!isNumber(value) || value <= 0) return undefined;
  return value < 1e12 ? value * 1000 : value;
}

/** Context remaining for one subagent, from its token count and window size. */
export function taskContextRemaining(task) {
  if (!isNumber(task.contextWindowSize) || task.contextWindowSize <= 0 || !isNumber(task.tokenCount)) {
    return undefined;
  }
  return remainingFromUsed((task.tokenCount / task.contextWindowSize) * 100);
}

/** Parts for one row: "reviewer (code-reviewer) · sonnet-4-5 · ctx 85% · 2m · Reading files". */
export function taskParts(task, { now = 0 } = {}) {
  const name = text(task.name);
  const agentType = text(task.agentType);
  const groups = [];

  const title = [{ text: name ?? agentType ?? text(task.type) ?? "agent", color: "blue" }];
  if (name && agentType && name !== agentType) title.push({ text: ` (${agentType})`, color: "gray" });
  groups.push(title);

  const model = shortModelId(task.model);
  if (model) groups.push([{ text: model, color: "cyan" }]);

  const context = taskContextRemaining(task);
  if (context !== undefined) groups.push([{ text: `ctx ${context}%`, color: levelColor(context) }]);

  const start = startMs(task.startTime);
  const elapsed = start !== undefined ? formatElapsed(now - start) : undefined;
  if (elapsed) groups.push([{ text: elapsed, color: "gray" }]);

  const status = STATUS[task.status];
  if (status) groups.push([status]);

  const label = text(task.label) ?? text(task.description);
  if (label) groups.push([{ text: label, color: "gray" }]);

  return groups.flatMap((group, index) => (index ? [SEPARATOR, ...group] : group));
}

/** All rows as JSON lines. Tasks without a string id are skipped. */
export function renderSubagentRows(input, { now = 0, color = true } = {}) {
  const tasks = Array.isArray(input?.tasks) ? input.tasks : [];
  const width = isNumber(input?.columns) && input.columns > 0 ? input.columns : undefined;
  return tasks
    .filter((task) => task && typeof task.id === "string" && task.id)
    .map((task) => {
      const content = renderParts(truncateParts(taskParts(task, { now }), width), color);
      return JSON.stringify({ id: task.id, content });
    })
    .join("\n");
}
