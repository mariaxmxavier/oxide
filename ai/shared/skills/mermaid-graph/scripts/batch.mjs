#!/usr/bin/env node
/**
 * Render every .mmd/.mermaid file in a directory with the same options.
 *
 * Usage: node scripts/batch.mjs --input-dir <dir> --output-dir <dir> [render options]
 * Accepts every render.mjs option except --input, --output and --block. Existing outputs are
 * kept unless --force is given. Exit 1 when any diagram fails; the others are still written.
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { isMain, loadRenderer } from "./mermaid.mjs";
import { parseArgs, render } from "./render.mjs";

const EXTENSION = { svg: ".svg", png: ".png", ascii: ".txt" };

/** Render a directory; returns { written, skipped, failed } lists of file names. */
export async function renderDirectory({ inputDir, outputDir, force = false, opts }, renderer) {
  const result = { written: [], skipped: [], failed: [] };
  mkdirSync(outputDir, { recursive: true });
  const files = readdirSync(inputDir).filter((name) => /\.(?:mmd|mermaid)$/i.test(name)).sort();
  for (const name of files) {
    const target = join(outputDir, basename(name).replace(/\.(?:mmd|mermaid)$/i, EXTENSION[opts.format]));
    if (existsSync(target) && !force) {
      result.skipped.push(name);
      continue;
    }
    try {
      writeFileSync(target, await render(readFileSync(join(inputDir, name), "utf8"), opts, renderer));
      result.written.push(name);
    } catch (error) {
      result.failed.push(`${name}: ${error.message}`);
    }
  }
  return result;
}

export async function main(argv = process.argv.slice(2)) {
  const rest = [];
  let inputDir;
  let outputDir;
  let force = false;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--input-dir") inputDir = argv[++i];
    else if (argv[i] === "--output-dir") outputDir = argv[++i];
    else if (argv[i] === "--force") force = true;
    else rest.push(argv[i]);
  }
  if (!inputDir || !outputDir) throw new Error("--input-dir and --output-dir are required");
  const opts = parseArgs(["--input", inputDir, ...rest]);
  const renderer = await loadRenderer();
  if (!renderer) throw new Error("@vercel/beautiful-mermaid is not installed; run `bun install` in the dotfiles checkout");
  const result = await renderDirectory({ inputDir, outputDir, force, opts }, renderer);
  console.log(`written ${result.written.length}, skipped ${result.skipped.length} (exists; --force replaces), failed ${result.failed.length}`);
  for (const line of result.failed) console.log(`failed ${line}`);
  return result.failed.length ? 1 : 0;
}

if (isMain(import.meta.url)) {
  main().then((code) => { process.exitCode = code; }, (error) => {
    console.error(`batch: ${error.message}`);
    process.exit(1);
  });
}
