/**
 * Stdin adapter for the status line: reads the JSON object Claude Code pipes in.
 *
 * Returns undefined, instead of blocking, when stdin is a terminal (the script was run by hand),
 * and undefined when the input is empty, unreadable or not a JSON object.
 */
import { readFileSync } from "node:fs";

export function readInput() {
  if (process.stdin.isTTY) return undefined;
  let raw;
  try {
    raw = readFileSync(0, "utf8");
  } catch {
    return undefined;
  }
  return parseInput(raw);
}

export function parseInput(raw) {
  try {
    const value = JSON.parse(String(raw ?? "").replace(/^﻿/, ""));
    return value && typeof value === "object" && !Array.isArray(value) ? value : undefined;
  } catch {
    return undefined;
  }
}
