// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Markdown to the rich view and back.
//
// The Markdown is split into its top-level blocks. Those the rich view can
// edit are read as HTML into its document; the rest (callouts, HTML blocks,
// `[toc]`, anything with other HTML in it) become raw blocks that keep their
// text exactly. Writing Markdown back, a block that was not changed is
// written as it was, byte for byte: only what was edited takes the rich
// view's way of writing Markdown.

import { generateJSON, type JSONContent } from "@tiptap/core";
import markdownIt, { type Token } from "markdown-it";
import mark from "markdown-it-mark";
import { taskLists } from "../markdown/render";
import { richExtensions } from "./schema";

const md = markdownIt({ html: true, linkify: false, breaks: false }).use(mark);
md.core.ruler.push("task_lists", taskLists);

const extensions = richExtensions();

/** Inline HTML the rich view has marks for, and the boxes of task lists. */
const INLINE_TAG = /^(<\/?(u|sup|sub|kbd|mark|br)\s*\/?>|<input type="checkbox" disabled( checked)?>)$/i;
const CALLOUT = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]/i;

/** A document for the rich view, and what each block was written as. */
export interface RichContent {
  doc: JSONContent;
  /** Each untouched block's Markdown, as the rich view writes it, to its source. */
  originals: Map<string, string[]>;
}

/** Whether the rich view must keep this block as written. */
function isRaw(tokens: Token[]): boolean {
  const first = tokens[0];
  if (first === undefined) return true;
  if (first.type === "html_block") return true;
  if (first.type === "blockquote_open" && CALLOUT.test(tokens[2]?.content ?? "")) return true;
  if (first.type === "paragraph_open" && (tokens[1]?.content.trim().toLowerCase() ?? "") === "[toc]") {
    return true;
  }
  for (const t of tokens) {
    if ((t.type === "th_open" || t.type === "td_open") && t.attrGet("style") !== null) return true;
    for (const c of t.children ?? []) {
      if (c.type === "html_inline" && !INLINE_TAG.test(c.content.trim())) return true;
    }
  }
  return false;
}

/** The top-level blocks: their tokens and the lines they span. */
function blocks(source: string): { tokens: Token[]; start: number; end: number }[] {
  const tokens = md.parse(source, {});
  const out: { tokens: Token[]; start: number; end: number }[] = [];
  let i = 0;
  while (i < tokens.length) {
    const open = tokens[i];
    if (open === undefined) break;
    let j = i;
    if (open.nesting === 1) {
      let depth = 0;
      for (; j < tokens.length; j++) {
        depth += tokens[j]?.nesting ?? 0;
        if (depth === 0) break;
      }
    }
    const [start, end] = open.map ?? [0, 0];
    out.push({ tokens: tokens.slice(i, j + 1), start, end });
    i = j + 1;
  }
  return out;
}

/** The element an HTML block leaves open, such as `details`, or `null`. */
function openElement(html: string): string | null {
  const first = /^\s*<([a-zA-Z][a-zA-Z0-9-]*)[\s>]/.exec(html);
  const name = first?.[1]?.toLowerCase();
  if (name === undefined || ["br", "hr", "img", "input"].includes(name)) return null;
  const opens = (html.match(new RegExp(`<${name}[\\s>]`, "gi")) ?? []).length;
  const ends = (html.match(new RegExp(`</${name}\\s*>`, "gi")) ?? []).length;
  return opens > ends ? name : null;
}

function closesElement(text: string, name: string): boolean {
  return new RegExp(`</${name}\\s*>`, "i").test(text);
}

/** Task lists as the rich view reads them. */
function forTiptap(html: string): string {
  if (!html.includes('class="task')) return html;
  const doc = new DOMParser().parseFromString(`<body>${html}</body>`, "text/html");
  for (const ul of doc.querySelectorAll("ul.tasks")) ul.setAttribute("data-type", "taskList");
  for (const li of doc.querySelectorAll("li.task")) {
    li.setAttribute("data-type", "taskItem");
    const box = li.querySelector('input[type="checkbox"]');
    li.setAttribute("data-checked", box?.hasAttribute("checked") === true ? "true" : "false");
    box?.remove();
  }
  return doc.body.innerHTML;
}

function nodesOf(html: string): JSONContent[] {
  const json = generateJSON(html, extensions) as JSONContent;
  return json.content ?? [];
}

const raw = (source: string): JSONContent => ({ type: "rawBlock", attrs: { source } });

/** Reads Markdown into the rich view. */
export function markdownToRich(source: string): RichContent {
  const lines = source.split("\n");
  const content: JSONContent[] = [];
  const originals = new Map<string, string[]>();
  const remember = (nodes: JSONContent[], text: string) => {
    const key = serializeBlocks(nodes);
    originals.set(key, [...(originals.get(key) ?? []), text]);
  };
  let line = 0;
  // Lines no block claims, such as link definitions, are kept raw.
  const gap = (until: number) => {
    const text = lines.slice(line, until).join("\n").trim();
    if (text !== "") {
      const node = raw(text);
      content.push(node);
      remember([node], text);
    }
  };
  const all = blocks(source);
  for (let k = 0; k < all.length; k++) {
    const b = all[k];
    if (b === undefined) continue;
    if (b.start < line) continue;
    gap(b.start);
    let end = b.end;
    // An HTML block ends at a blank line, but the element it opens may go on:
    // it takes the blocks up to its end tag.
    const opened = b.tokens[0]?.type === "html_block" ? openElement(b.tokens[0].content) : null;
    if (opened !== null) {
      for (let n = k + 1; n < all.length; n++) {
        const next = all[n];
        if (next === undefined) break;
        end = next.end;
        k = n;
        if (closesElement(lines.slice(next.start, next.end).join("\n"), opened)) break;
      }
    }
    const text = lines.slice(b.start, end).join("\n").replace(/\s+$/, "");
    line = Math.max(line, end);
    if (opened !== null || isRaw(b.tokens)) {
      const node = raw(text);
      content.push(node);
      remember([node], text);
      continue;
    }
    const nodes = nodesOf(forTiptap(md.renderer.render(b.tokens, md.options, {})));
    if (nodes.length === 0) continue;
    content.push(...nodes);
    remember(nodes, text);
  }
  gap(lines.length);
  return {
    doc: { type: "doc", content: content.length === 0 ? [{ type: "paragraph" }] : content },
    originals,
  };
}

/** Writes the rich view's document as Markdown, untouched blocks as they were. */
export function richToMarkdown(doc: JSONContent, originals?: Map<string, string[]>): string {
  const left = new Map([...(originals ?? new Map<string, string[]>())].map(([k, v]) => [k, [...v]]));
  const parts: string[] = [];
  for (const node of doc.content ?? []) {
    const written = serializeBlocks([node]);
    if (written === "") continue;
    const kept = left.get(written)?.shift();
    parts.push(kept ?? written);
  }
  return parts.length === 0 ? "" : `${parts.join("\n\n")}\n`;
}

// Writing Markdown.

/** Blocks as Markdown, a blank line between them. */
export function serializeBlocks(nodes: readonly JSONContent[]): string {
  return nodes
    .map(block)
    .filter((s) => s !== "")
    .join("\n\n");
}

function indentLines(text: string, prefix: string, first = prefix): string {
  return text
    .split("\n")
    .map((l, i) => (i === 0 ? first + l : l === "" ? "" : prefix + l))
    .join("\n");
}

function block(node: JSONContent): string {
  const children = node.content ?? [];
  switch (node.type) {
    case "paragraph":
      return lineStart(inline(children));
    case "heading": {
      const level = Number(node.attrs?.level ?? 1);
      return `${"#".repeat(Math.min(6, Math.max(1, level)))} ${inline(children)}`;
    }
    case "blockquote":
      return serializeBlocks(children)
        .split("\n")
        .map((l) => (l === "" ? ">" : `> ${l}`))
        .join("\n");
    case "bulletList":
      return children.map((item) => listItem(item, "- ")).join("\n");
    case "orderedList": {
      const start = Number(node.attrs?.start ?? 1);
      return children.map((item, i) => listItem(item, `${String(start + i)}. `)).join("\n");
    }
    case "taskList":
      return children
        .map((item) => listItem(item, "- ", item.attrs?.checked === true ? "[x] " : "[ ] "))
        .join("\n");
    case "codeBlock": {
      const text = children.map((c) => c.text ?? "").join("");
      const fence = text.includes("```") ? "````" : "```";
      const lang = typeof node.attrs?.language === "string" ? node.attrs.language : "";
      return `${fence}${lang}\n${text}\n${fence}`;
    }
    case "horizontalRule":
      return "---";
    case "table":
      return table(node);
    case "rawBlock":
      return String(node.attrs?.source ?? "");
    case "image":
      return image(node);
    default:
      return serializeBlocks(children);
  }
}

/** A list item: its marker, then its blocks under it. */
function listItem(item: JSONContent, marker: string, check = ""): string {
  const parts = item.content ?? [];
  const pad = " ".repeat(marker.length);
  let out = "";
  parts.forEach((part, i) => {
    const text = block(part);
    if (i === 0) {
      out = indentLines(text, pad, marker + check);
      return;
    }
    // A nested list follows its line; anything else after a blank line.
    const nested = part.type === "bulletList" || part.type === "orderedList" || part.type === "taskList";
    out += (nested ? "\n" : "\n\n") + indentLines(text, pad);
  });
  return out === "" ? marker + check.trimEnd() : out;
}

function table(node: JSONContent): string {
  const rows = node.content ?? [];
  const cell = (c: JSONContent) =>
    (c.content ?? [])
      .map((p) => inline(p.content ?? []))
      .join("<br>")
      .replace(/\|/g, "\\|")
      .replace(/\n/g, " ");
  const line = (r: JSONContent) => `| ${(r.content ?? []).map(cell).join(" | ")} |`;
  const first = rows[0];
  if (first === undefined) return "";
  const width = (first.content ?? []).length;
  const rule = `|${Array.from({ length: width }, () => " --- ").join("|")}|`;
  return [line(first), rule, ...rows.slice(1).map(line)].join("\n");
}

function image(node: JSONContent): string {
  const alt = String(node.attrs?.alt ?? "").replace(/[[\]]/g, "");
  const src = String(node.attrs?.src ?? "");
  const title: unknown = node.attrs?.title;
  return typeof title === "string" && title !== ""
    ? `![${alt}](${src} "${title.replace(/"/g, '\\"')}")`
    : `![${alt}](${src})`;
}

/** Escapes what would begin a block at the start of a paragraph. */
function lineStart(text: string): string {
  return text.replace(/^(#{1,6}[ \t]|>|[-+*][ \t]|\d+[.)][ \t]|[-*_]{3,}\s*$|=+\s*$)/, "\\$1");
}

/** The order marks open in: the outermost first. */
const MARK_ORDER = [
  "link",
  "bold",
  "italic",
  "strike",
  "highlight",
  "underline",
  "superscript",
  "subscript",
  "kbd",
  "code",
];

interface MarkJson {
  type: string;
  attrs?: Record<string, unknown>;
}

function opens(m: MarkJson): string {
  switch (m.type) {
    case "bold":
      return "**";
    case "italic":
      return "*";
    case "strike":
      return "~~";
    case "highlight":
      return "==";
    case "underline":
      return "<u>";
    case "superscript":
      return "<sup>";
    case "subscript":
      return "<sub>";
    case "kbd":
      return "<kbd>";
    case "code":
      return "`";
    case "link":
      return "[";
    default:
      return "";
  }
}

function closes(m: MarkJson): string {
  switch (m.type) {
    case "underline":
      return "</u>";
    case "superscript":
      return "</sup>";
    case "subscript":
      return "</sub>";
    case "kbd":
      return "</kbd>";
    case "link": {
      const raw = m.attrs?.href;
      const href = (typeof raw === "string" ? raw : "").replace(/[()\s]/g, (c) => encodeURIComponent(c));
      const title = m.attrs?.title;
      return typeof title === "string" && title !== ""
        ? `](${href} "${title.replace(/"/g, '\\"')}")`
        : `](${href})`;
    }
    default:
      return opens(m);
  }
}

const sameMark = (a: MarkJson, b: MarkJson) =>
  a.type === b.type && JSON.stringify(a.attrs ?? {}) === JSON.stringify(b.attrs ?? {});

function escapeText(text: string): string {
  return text
    .replace(/\\/g, "\\\\")
    .replace(/([*_`~])/g, "\\$1")
    .replace(/==/g, "\\=\\=")
    .replace(/&(?=[a-zA-Z#][a-zA-Z0-9]*;)/g, "&amp;")
    .replace(/</g, "&lt;");
}

/** Inline content as Markdown, marks opened and closed as few times as can be. */
function inline(nodes: readonly JSONContent[]): string {
  let out = "";
  let active: MarkJson[] = [];
  let trailing = "";
  const closeTo = (keep: number) => {
    for (let i = active.length - 1; i >= keep; i--) {
      const m = active[i];
      if (m !== undefined) out += closes(m);
    }
    active = active.slice(0, keep);
  };
  for (const node of nodes) {
    if (node.type === "hardBreak") {
      closeTo(0);
      out += trailing + "\\\n";
      trailing = "";
      continue;
    }
    if (node.type === "image") {
      closeTo(0);
      out += trailing + image(node);
      trailing = "";
      continue;
    }
    const marks = [...((node.marks ?? []) as MarkJson[])].sort(
      (a, b) => MARK_ORDER.indexOf(a.type) - MARK_ORDER.indexOf(b.type),
    );
    let keep = 0;
    while (keep < active.length && keep < marks.length) {
      const a = active[keep];
      const m = marks[keep];
      if (a === undefined || m === undefined || !sameMark(a, m)) break;
      keep += 1;
    }
    const text = node.text ?? "";
    const code = marks.some((m) => m.type === "code");
    // Spaces stay outside the marks around them.
    const lead = code ? "" : (/^\s*/.exec(text)?.[0] ?? "");
    const tail = code ? "" : (/\s*$/.exec(text.slice(lead.length))?.[0] ?? "");
    const core = text.slice(lead.length, text.length - tail.length);
    closeTo(keep);
    out += trailing;
    trailing = "";
    if (core === "" && !code) {
      out += lead + tail;
      continue;
    }
    out += lead;
    for (const m of marks.slice(keep)) {
      out += opens(m);
      active.push(m);
    }
    out += code ? core : escapeText(core);
    trailing = tail;
  }
  closeTo(0);
  return out + trailing;
}
