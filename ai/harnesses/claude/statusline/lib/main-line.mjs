/**
 * Pure renderer for the main Claude Code status line.
 *
 * renderMainLine(input, git, options) turns the status line JSON that Claude Code writes to stdin
 * (https://code.claude.com/docs/en/statusline#available-data) plus the git facts gathered by
 * lib/git.mjs into one line of text. Each segment is omitted when its data is missing. When
 * `columns` is known, the lowest-priority segments are dropped until the line fits.
 *
 * No I/O: the clock (`now`), terminal width and color switch all come in through `options`.
 */
import { partsWidth, renderParts } from "./ansi.mjs";
import {
  baseName,
  formatCountdown,
  formatElapsed,
  formatUsd,
  isNumber,
  levelColor,
  modelName,
  parseRepoSlug,
  remainingFromUsed,
} from "./format.mjs";

const SEPARATOR = { text: " | ", color: "gray" };
const WINDOW_SEPARATOR = { text: " · ", color: "gray" };

/** Claude Code adds spacing on both sides; stay this many columns under COLUMNS. */
const EDGE = 4;

/** Rate-limit windows shown in the usage segment, in order. */
const WINDOWS = [
  ["five_hour", "5h"],
  ["seven_day", "7d"],
  ["spend_limit", "spend"],
];

function segment(id, priority, parts) {
  const kept = parts.filter((part) => part && part.text);
  return kept.length ? { id, priority, parts: kept } : undefined;
}

function repoSlug(input, git) {
  const repo = input.workspace?.repo;
  if (repo && typeof repo.owner === "string" && typeof repo.name === "string" && repo.owner && repo.name) {
    return `${repo.owner}/${repo.name}`;
  }
  return parseRepoSlug(git.remoteUrl);
}

function contextRemaining(input) {
  const window = input.context_window ?? {};
  const fromUsed = remainingFromUsed(window.used_percentage);
  if (fromUsed !== undefined) return fromUsed;
  return isNumber(window.remaining_percentage)
    ? Math.round(Math.min(100, Math.max(0, window.remaining_percentage)))
    : undefined;
}

/** Parts for the rate-limit windows: "5h 62% ↺1h12m · 7d 88% ↺3d". Empty when none are present. */
export function usageParts(rateLimits, now) {
  const parts = [];
  for (const [key, label] of WINDOWS) {
    const window = rateLimits?.[key];
    const remaining = remainingFromUsed(window?.used_percentage);
    if (remaining === undefined) continue;
    if (parts.length) parts.push(WINDOW_SEPARATOR);
    parts.push({ text: `${label} ${remaining}%`, color: levelColor(remaining) });
    if (isNumber(window.resets_at)) {
      parts.push({ text: ` ↺${formatCountdown(window.resets_at * 1000 - now)}`, color: "gray" });
    }
  }
  return parts;
}

/** Segments in display order. Higher priority survives longer when the line is too wide. */
export function mainSegments(input, git = {}, { now = 0 } = {}) {
  const dir = baseName(input.workspace?.current_dir ?? input.cwd);
  const diff = git.diff;
  const showDiff = diff && (diff.added > 0 || diff.removed > 0);
  const context = contextRemaining(input);
  const cost = input.cost ?? {};

  return [
    segment("repo", 5, [{ text: repoSlug(input, git), color: "blue" }]),
    segment("dir", 6, [{ text: dir, color: "bold" }]),
    segment("branch", 7, [{ text: git.branch, color: "magenta" }]),
    showDiff &&
      segment("diff", 4, [
        { text: `+${diff.added}`, color: "green" },
        { text: " " },
        { text: `-${diff.removed}`, color: "red" },
      ]),
    segment("model", 8, [{ text: modelName(input.model?.display_name), color: "cyan" }]),
    segment("claude", 0, [{ text: "Claude", color: "magenta" }]),
    context !== undefined && segment("context", 10, [{ text: `ctx ${context}%`, color: levelColor(context) }]),
    segment("usage", 9, usageParts(input.rate_limits, now)),
    segment("cost", 3, [{ text: formatUsd(cost.total_cost_usd) }]),
    segment("duration", 2, [{ text: formatElapsed(cost.total_duration_ms), color: "gray" }]),
    segment("session", 1, [{ text: typeof input.session_id === "string" ? input.session_id : undefined, color: "gray" }]),
  ].filter(Boolean);
}

function joinSegments(segments) {
  return segments.flatMap((seg, index) => (index ? [SEPARATOR, ...seg.parts] : seg.parts));
}

/** Drop the lowest-priority segments until the joined line fits `maxWidth` (keeps at least one). */
export function fitSegments(segments, maxWidth) {
  if (!(maxWidth > 0)) return segments;
  let kept = [...segments];
  while (kept.length > 1 && partsWidth(joinSegments(kept)) > maxWidth) {
    const lowest = kept.reduce((min, seg) => (seg.priority < min.priority ? seg : min));
    kept = kept.filter((seg) => seg !== lowest);
  }
  return kept;
}

export function renderMainLine(input, git = {}, { now = 0, columns, color = true } = {}) {
  const segments = fitSegments(mainSegments(input ?? {}, git, { now }), isNumber(columns) ? columns - EDGE : undefined);
  return renderParts(joinSegments(segments), color);
}

/** Last-resort line used when rendering throws: model, Claude label and directory, uncolored. */
export function fallbackLine(input) {
  try {
    return [modelName(input?.model?.display_name), "Claude", baseName(input?.workspace?.current_dir ?? input?.cwd)]
      .filter(Boolean)
      .join(" | ");
  } catch {
    return "";
  }
}
