// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// What the toolbar does to Markdown: each command takes the text and the
// selection and gives back one change and the selection after it. They know
// nothing of the editor, which applies the change (see MarkdownSource).

/** The text and what is selected in it. */
export interface Selection {
  doc: string;
  from: number;
  to: number;
}

/** One change: replace `from`–`to` with `insert`, then select `anchor`–`head`. */
export interface Change {
  from: number;
  to: number;
  insert: string;
  anchor: number;
  head: number;
}

/**
 * Wraps the selection in `before` and `after`, such as `**`, or unwraps it if
 * it is wrapped already. With nothing selected, `placeholder` is inserted and
 * selected.
 */
export function wrap(
  { doc, from, to }: Selection,
  before: string,
  after: string,
  placeholder = "text",
): Change {
  const selected = doc.slice(from, to);
  // Already wrapped, inside the selection or just around it.
  if (
    selected.length >= before.length + after.length &&
    selected.startsWith(before) &&
    selected.endsWith(after)
  ) {
    const inner = selected.slice(before.length, selected.length - after.length);
    return { from, to, insert: inner, anchor: from, head: from + inner.length };
  }
  if (doc.slice(from - before.length, from) === before && doc.slice(to, to + after.length) === after) {
    return {
      from: from - before.length,
      to: to + after.length,
      insert: selected,
      anchor: from - before.length,
      head: to - before.length,
    };
  }
  const inner = selected === "" ? placeholder : selected;
  return {
    from,
    to,
    insert: before + inner + after,
    anchor: from + before.length,
    head: from + before.length + inner.length,
  };
}

/** The start of the line `at` is on, and the end of the line `to` is on. */
function lineRange(doc: string, from: number, to: number): { start: number; end: number } {
  const start = doc.lastIndexOf("\n", from - 1) + 1;
  // A selection ending at the start of a line does not take that line.
  const last = to > from && doc[to - 1] === "\n" ? to - 1 : to;
  const next = doc.indexOf("\n", last);
  return { start, end: next === -1 ? doc.length : next };
}

/** Replaces every selected line with `edit(line, index)`, keeping the lines selected. */
function eachLine(
  sel: Selection,
  edit: (line: string, index: number) => string,
): Change {
  const { start, end } = lineRange(sel.doc, sel.from, sel.to);
  const lines = sel.doc.slice(start, end).split("\n");
  const insert = lines.map(edit).join("\n");
  if (lines.length === 1) {
    // One line: keep the cursor where it was in its text.
    const shift = insert.length - (end - start);
    const cursor = Math.max(start, sel.to + shift);
    return { from: start, to: end, insert, anchor: Math.max(start, sel.from + shift), head: cursor };
  }
  return { from: start, to: end, insert, anchor: start, head: start + insert.length };
}

const HEADING = /^#{1,6}[ \t]+/;
const QUOTE = /^>[ \t]?/;
const BULLET = /^([ \t]*)[-*+][ \t]+(?!\[[ xX]\][ \t])/;
const NUMBERED = /^([ \t]*)\d+[.)][ \t]+/;
const TASK = /^([ \t]*)[-*+][ \t]+\[[ xX]\][ \t]+/;

/** Sets the selected lines' heading level, 1 to 6; 0 makes them paragraphs. */
export function heading(sel: Selection, level: number): Change {
  const mark = level === 0 ? "" : `${"#".repeat(level)} `;
  return eachLine(sel, (line) => mark + line.replace(HEADING, ""));
}

/** The heading level of the line the cursor is on; 0 for a paragraph. */
export function headingAt(doc: string, at: number): number {
  const start = doc.lastIndexOf("\n", at - 1) + 1;
  const match = /^(#{1,6})[ \t]/.exec(doc.slice(start, start + 8));
  return match?.[1]?.length ?? 0;
}

export type ListKind = "bullet" | "numbered" | "task";

const LIST_PATTERNS: Record<ListKind, RegExp> = {
  bullet: BULLET,
  numbered: NUMBERED,
  task: TASK,
};

/**
 * Makes the selected lines a list of `kind`, or plain lines again if they
 * are one already. Another kind of list becomes this kind.
 */
export function list(sel: Selection, kind: ListKind): Change {
  const { start, end } = lineRange(sel.doc, sel.from, sel.to);
  const lines = sel.doc.slice(start, end).split("\n");
  const filled = lines.filter((l) => l.trim() !== "");
  const already = filled.length > 0 && filled.every((l) => LIST_PATTERNS[kind].test(l));
  let n = 0;
  return eachLine(sel, (line) => {
    const indent = /^[ \t]*/.exec(line)?.[0] ?? "";
    const text = line.replace(TASK, "").replace(NUMBERED, "").replace(BULLET, "").trimStart();
    if (already) return indent + text;
    if (line.trim() === "" && lines.length > 1) return line;
    n += 1;
    const marker = kind === "bullet" ? "- " : kind === "numbered" ? `${String(n)}. ` : "- [ ] ";
    return indent + marker + text;
  });
}

/** Quotes the selected lines, or unquotes them if all are quoted. */
export function quote(sel: Selection): Change {
  const { start, end } = lineRange(sel.doc, sel.from, sel.to);
  const lines = sel.doc.slice(start, end).split("\n");
  const quoted = lines.every((l) => QUOTE.test(l));
  return eachLine(sel, (line) => (quoted ? line.replace(QUOTE, "") : `> ${line}`));
}

/** Indents the selected lines four spaces, which nests a list item; or outdents them. */
export function indent(sel: Selection, outdent = false): Change {
  return eachLine(sel, (line) =>
    outdent ? line.replace(/^( {1,4}|\t)/, "") : line === "" ? line : `    ${line}`,
  );
}

/**
 * Inserts `block` on lines of its own, a blank line from what is around it.
 * The text `select` in it (its first match) is selected afterwards, or the
 * cursor goes to its end.
 */
export function insertBlock(sel: Selection, block: string, select?: string): Change {
  const { doc, from, to } = sel;
  const before = doc.slice(0, from);
  const after = doc.slice(to);
  const lead = before === "" || before.endsWith("\n\n") ? "" : before.endsWith("\n") ? "\n" : "\n\n";
  const tail = after === "" ? "\n" : after.startsWith("\n\n") ? "" : after.startsWith("\n") ? "\n" : "\n\n";
  const insert = lead + block + tail;
  const base = from + lead.length;
  const at = select === undefined ? -1 : block.indexOf(select);
  if (select !== undefined && at !== -1) {
    return { from, to, insert, anchor: base + at, head: base + at + select.length };
  }
  return { from, to, insert, anchor: base + block.length, head: base + block.length };
}

/** Inserts `text` in place of the selection, with the cursor after it. */
export function insertText(sel: Selection, text: string, select?: string): Change {
  const at = select === undefined ? -1 : text.indexOf(select);
  if (select !== undefined && at !== -1) {
    return {
      from: sel.from,
      to: sel.to,
      insert: text,
      anchor: sel.from + at,
      head: sel.from + at + select.length,
    };
  }
  return {
    from: sel.from,
    to: sel.to,
    insert: text,
    anchor: sel.from + text.length,
    head: sel.from + text.length,
  };
}

/** A fenced code block, around the selection if there is one. */
export function codeBlock(sel: Selection, language = ""): Change {
  const inner = sel.doc.slice(sel.from, sel.to);
  const block = `\`\`\`${language}\n${inner === "" ? "code" : inner}\n\`\`\``;
  return insertBlock(sel, block, inner === "" ? "code" : undefined);
}

/** A callout of `kind`, such as NOTE, holding the selection. */
export function callout(sel: Selection, kind = "NOTE"): Change {
  const inner = sel.doc.slice(sel.from, sel.to);
  const body = (inner === "" ? "Text" : inner)
    .split("\n")
    .map((l) => `> ${l}`)
    .join("\n");
  return insertBlock(sel, `> [!${kind}]\n${body}`, inner === "" ? "Text" : undefined);
}

/** A table of `rows` body rows and `columns` columns, its first heading selected. */
export function table(sel: Selection, rows: number, columns: number): Change {
  const cells = (make: (c: number) => string) =>
    `| ${Array.from({ length: columns }, (_, c) => make(c)).join(" | ")} |`;
  const head = cells((c) => `Heading ${String(c + 1)}`);
  const rule = `|${Array.from({ length: columns }, () => " --- ").join("|")}|`;
  const body = Array.from({ length: rows }, () => cells(() => "   ")).join("\n");
  return insertBlock(sel, [head, rule, body].join("\n"), "Heading 1");
}

/** A link around the selection: `[text](url)`. */
export function link(sel: Selection, url: string, text?: string): Change {
  const label = text ?? (sel.doc.slice(sel.from, sel.to) || url);
  return insertText(sel, `[${label}](${url})`);
}

/**
 * An image. With a width it is written as an `<img>` tag, which Markdown
 * cannot size; a caption makes it a figure.
 */
export function image(
  sel: Selection,
  src: string,
  { alt = "", width, caption }: { alt?: string; width?: number; caption?: string } = {},
): Change {
  const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
  let html: string;
  if (width === undefined && (caption ?? "") === "") {
    return insertText(sel, `![${alt.replace(/[[\]]/g, "")}](${src})`);
  }
  const img = `<img src="${esc(src)}" alt="${esc(alt)}"${width === undefined ? "" : ` width="${String(width)}"`}>`;
  if ((caption ?? "") === "") {
    html = img;
  } else {
    html = `<figure>\n${img}\n<figcaption>${esc(caption ?? "")}</figcaption>\n</figure>`;
  }
  return insertBlock(sel, html);
}

/** A collapsible section holding the selection. */
export function details(sel: Selection): Change {
  const inner = sel.doc.slice(sel.from, sel.to);
  return insertBlock(
    sel,
    `<details>\n<summary>Summary</summary>\n\n${inner === "" ? "Hidden text." : inner}\n\n</details>`,
    "Summary",
  );
}

/** A footnote: its mark at the cursor, its text at the end of the document. */
export function footnote(sel: Selection): Change {
  const used = [...sel.doc.matchAll(/\[\^(\d+)\]/g)].map((m) => Number(m[1]));
  const n = (used.length === 0 ? 0 : Math.max(...used)) + 1;
  const mark = `[^${String(n)}]`;
  // The mark goes in place; the note is added at the end, which is past it,
  // so the change runs from the cursor to the end.
  const rest = sel.doc.slice(sel.to);
  const ending = mark + rest;
  const sep = ending.endsWith("\n\n") ? "" : ending.endsWith("\n") ? "\n" : "\n\n";
  const note = `${mark}: Note.`;
  const insert = `${ending}${sep}${note}\n`;
  const noteAt = sel.from + ending.length + sep.length + mark.length + 2;
  return {
    from: sel.from,
    to: sel.doc.length,
    insert,
    anchor: noteAt,
    head: noteAt + "Note.".length,
  };
}

/** An HTML block to write into. */
export function htmlBlock(sel: Selection): Change {
  const inner = sel.doc.slice(sel.from, sel.to);
  return insertBlock(sel, `<div>\n\n${inner === "" ? "Text" : inner}\n\n</div>`, inner === "" ? "Text" : undefined);
}

/** Takes Markdown and HTML emphasis off the selection. */
export function clearFormatting(sel: Selection): Change {
  const selected = sel.doc.slice(sel.from, sel.to);
  const cleared = selected
    .replace(/<\/?(u|sup|sub|kbd|mark|strong|em|b|i|s|del|ins|small|span)(\s[^>]*)?>/gi, "")
    .replace(/(\*\*|__|~~|==)(.+?)\1/g, "$2")
    .replace(/(\*|_)(.+?)\1/g, "$2")
    .replace(/`([^`]+)`/g, "$1");
  return { from: sel.from, to: sel.to, insert: cleared, anchor: sel.from, head: sel.from + cleared.length };
}

/** "Line 20, column 4", counted from 1. */
export function position(doc: string, at: number): { line: number; column: number } {
  const before = doc.slice(0, at);
  const line = before.split("\n").length;
  return { line, column: at - (before.lastIndexOf("\n") + 1) + 1 };
}
