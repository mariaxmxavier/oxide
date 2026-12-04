#!/usr/bin/env node
/**
 * Render one Mermaid diagram to SVG, PNG or terminal text with @vercel/beautiful-mermaid.
 *
 * Usage: node scripts/render.mjs --input <file.mmd|file.md> [--output <file>] [options]
 * The diagram is linted first (scripts/mermaid.mjs); a lint problem exits 1 without output.
 * Run with --help for every option.
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { isMain, lint, loadRenderer, mermaidBlocks, rendererSource } from "./mermaid.mjs";

export const HELP = `Usage: node scripts/render.mjs --input <file> [options]

  -i, --input <file>        .mmd/.mermaid file, or Markdown with fenced mermaid blocks [required]
      --block <n>           which mermaid block of a Markdown input (1-based, default 1)
  -o, --output <file>       output file (default: stdout; <input>.png for PNG)
  -f, --format <fmt>        svg | png | ascii (default: svg)
  -t, --theme <name>        built-in theme (node scripts/themes.mjs); default: vercel-dark
      --bg, --fg <hex>      base colors (override the theme)
      --line, --accent, --muted, --surface, --border <hex>
                            connector, arrow, secondary text, node fill and stroke colors
      --font <name>         SVG font family (default: Geist)
      --transparent         no background (SVG and PNG)
      --padding <n>         SVG canvas padding (default 40)
      --node-spacing <n>    SVG spacing between sibling nodes (default 24)
      --layer-spacing <n>   SVG spacing between layers (default 40)
      --animate             SVG rank-by-rank animation (SVG only; ignored for PNG)
      --width <n>           PNG width in pixels, 100-10000 (default 800)
      --use-ascii           plain ASCII instead of Unicode box drawing (ascii format)
      --padding-x, --padding-y, --box-border-padding <n>
                            terminal spacing (ascii format)
  -h, --help                show this help`;

const NUMBER = { "--padding": "padding", "--node-spacing": "nodeSpacing", "--layer-spacing": "layerSpacing", "--padding-x": "paddingX", "--padding-y": "paddingY", "--box-border-padding": "boxBorderPadding" };
const COLOR = ["bg", "fg", "line", "accent", "muted", "surface", "border"];

/** Parse argv into options; throws an Error with a usage message on bad input. */
export function parseArgs(argv) {
  const opts = { format: "svg", block: 1 };
  for (let i = 0; i < argv.length; i++) {
    const key = argv[i];
    const value = () => {
      const next = argv[++i];
      if (next === undefined) throw new Error(`${key} requires a value`);
      return next;
    };
    if (key === "-h" || key === "--help") opts.help = true;
    else if (key === "-i" || key === "--input") opts.input = value();
    else if (key === "-o" || key === "--output") opts.output = value();
    else if (key === "-f" || key === "--format") opts.format = value();
    else if (key === "-t" || key === "--theme") opts.theme = value();
    else if (key === "--block") opts.block = Number(value());
    else if (key === "--font") opts.font = value();
    else if (key === "--width") opts.width = value();
    else if (key === "--transparent") opts.transparent = true;
    else if (key === "--animate") opts.animate = true;
    else if (key === "--use-ascii") opts.useAscii = true;
    else if (NUMBER[key]) {
      const n = Number(value());
      if (!Number.isFinite(n) || n < 0) throw new Error(`${key} needs a non-negative number`);
      opts[NUMBER[key]] = n;
    } else if (COLOR.includes(key.slice(2))) opts[key.slice(2)] = value();
    else throw new Error(`unknown option ${key}; run with --help`);
  }
  if (opts.help) return opts;
  if (!opts.input) throw new Error("--input is required; run with --help");
  if (!["svg", "png", "ascii"].includes(opts.format)) throw new Error(`unsupported format ${opts.format}; use svg, png or ascii`);
  if (!Number.isInteger(opts.block) || opts.block < 1) throw new Error("--block needs a positive integer");
  return opts;
}

/** The Mermaid source selected by the options. */
export function readSource(opts) {
  if (!existsSync(opts.input)) throw new Error(`input not found: ${opts.input}`);
  const text = readFileSync(opts.input, "utf8");
  if (!/\.(?:md|markdown|mdx)$/i.test(opts.input)) return text;
  const blocks = mermaidBlocks(opts.input, text);
  if (!blocks[opts.block - 1]) throw new Error(`${opts.input} has ${blocks.length} mermaid block(s); --block ${opts.block} does not exist`);
  return blocks[opts.block - 1].source;
}

/** Render the source; returns a string (svg, ascii) or a Buffer (png). */
export async function render(source, opts, renderer) {
  const problems = lint(source);
  if (problems.length) throw new Error(`diagram does not parse:\n${problems.map((p) => `  line ${p.line}: ${p.message}`).join("\n")}`);
  const { THEMES, renderMermaid, renderMermaidAscii } = renderer;
  if (opts.theme && !Object.hasOwn(THEMES, opts.theme)) throw new Error(`unknown theme ${opts.theme}; run node scripts/themes.mjs`);
  const colors = { ...(opts.theme ? THEMES[opts.theme] : {}) };
  for (const key of COLOR) if (opts[key]) colors[key] = opts[key];
  const body = rendererSource(source);

  if (opts.format === "ascii") {
    const { useAscii, paddingX, paddingY, boxBorderPadding } = opts;
    return renderMermaidAscii(body, { useAscii, paddingX, paddingY, boxBorderPadding });
  }
  const svg = await renderMermaid(body, {
    ...colors,
    ...(opts.font && { font: opts.font }),
    ...(opts.transparent && { transparent: true }),
    ...(opts.padding !== undefined && { padding: opts.padding }),
    ...(opts.nodeSpacing !== undefined && { nodeSpacing: opts.nodeSpacing }),
    ...(opts.layerSpacing !== undefined && { layerSpacing: opts.layerSpacing }),
    ...(opts.animate && opts.format === "svg" && { animate: true }),
  });
  if (opts.format === "svg") return svg;
  const { renderSvgToPng, parsePngWidth, DEFAULT_PNG_WIDTH } = await import("./png.mjs");
  return renderSvgToPng(svg, parsePngWidth(opts.width ?? DEFAULT_PNG_WIDTH));
}

/** Default output path: PNG cannot go to stdout. */
export function outputPath(opts) {
  if (opts.output || opts.format !== "png") return opts.output;
  return /\.(?:mmd|mermaid)$/i.test(opts.input) ? opts.input.replace(/\.(?:mmd|mermaid)$/i, ".png") : `${opts.input}.png`;
}

export async function main(argv = process.argv.slice(2)) {
  const opts = parseArgs(argv);
  if (opts.help) return void console.log(HELP);
  const renderer = await loadRenderer();
  if (!renderer) throw new Error("@vercel/beautiful-mermaid is not installed; run `bun install` in the dotfiles checkout");
  const result = await render(readSource(opts), opts, renderer);
  const target = outputPath(opts);
  if (!target) return void process.stdout.write(result.endsWith("\n") ? result : `${result}\n`);
  writeFileSync(target, result);
  console.error(`${opts.format.toUpperCase()} written to ${target}`);
}

if (isMain(import.meta.url)) {
  main().catch((error) => {
    console.error(`render: ${error.message}`);
    process.exit(1);
  });
}
