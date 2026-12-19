// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// A document's Markdown as HTML to show. Beside CommonMark and tables, it
// reads task lists (`- [ ]`), highlights (`==text==`), footnotes (`[^1]`),
// emoji (`:name:`), callouts (`> [!NOTE]`) and `[toc]`. HTML in the text is
// kept, and everything is cleaned with DOMPurify before it is shown; the
// server cleans it on save as well.

import DOMPurify from "dompurify";
import markdownIt, { type MarkdownIt, type StateCore, type Token } from "markdown-it";
import { full as emoji } from "markdown-it-emoji";
import footnote from "markdown-it-footnote";
import mark from "markdown-it-mark";

/** The kinds of callout, as GitHub writes them, and their titles. */
export const CALLOUTS = {
  NOTE: "Note",
  TIP: "Tip",
  IMPORTANT: "Important",
  WARNING: "Warning",
  CAUTION: "Caution",
} as const;

/** "Before you start" → "before-you-start". */
export function slug(text: string): string {
  return (
    text
      .toLowerCase()
      .trim()
      .replace(/[^\p{L}\p{N}\s-]/gu, "")
      .replace(/\s+/g, "-") || "section"
  );
}

/** Gives every heading an id, unique in the document, for links and `[toc]`. */
function headingIds(state: StateCore) {
  const seen = new Map<string, number>();
  const tokens = state.tokens;
  for (let i = 0; i < tokens.length; i++) {
    const open = tokens[i];
    if (open?.type !== "heading_open") continue;
    const text = tokens[i + 1]?.content ?? "";
    const base = slug(text);
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    open.attrSet("id", n === 0 ? base : `${base}-${String(n + 1)}`);
  }
}

/** `[ ]` and `[x]` at the start of a list item become checkboxes. */
export function taskLists(state: StateCore) {
  const tokens = state.tokens;
  for (let i = 2; i < tokens.length; i++) {
    const inline = tokens[i];
    if (inline?.type !== "inline") continue;
    if (tokens[i - 1]?.type !== "paragraph_open" || tokens[i - 2]?.type !== "list_item_open") {
      continue;
    }
    const match = /^\[([ xX])\][ \t]/.exec(inline.content);
    const first = inline.children?.[0];
    if (match === null || first?.type !== "text") continue;
    const checked = match[1] !== " ";
    first.content = first.content.slice(4);
    const box = new state.Token("html_inline", "", 0);
    box.content = `<input type="checkbox" disabled${checked ? " checked" : ""}> `;
    inline.children?.unshift(box);
    tokens[i - 2]?.attrJoin("class", "task");
    // The list it is in.
    for (let j = i - 3; j >= 0; j--) {
      const t = tokens[j];
      if (t?.type === "bullet_list_open" || t?.type === "ordered_list_open") {
        if (t.level === (tokens[i - 2]?.level ?? 0) - 1) {
          t.attrSet("class", "tasks");
          break;
        }
      }
    }
  }
}

/** A quote starting `[!NOTE]` (or another kind) becomes a callout. */
function callouts(state: StateCore) {
  const tokens = state.tokens;
  for (let i = 0; i < tokens.length; i++) {
    const open = tokens[i];
    if (open?.type !== "blockquote_open") continue;
    const inline = tokens[i + 2];
    if (tokens[i + 1]?.type !== "paragraph_open" || inline?.type !== "inline") continue;
    const match = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\][ \t]*(?:\n|$)/i.exec(inline.content);
    if (match === null) continue;
    const kind = (match[1] ?? "NOTE").toUpperCase() as keyof typeof CALLOUTS;
    open.attrJoin("class", `callout callout-${kind.toLowerCase()}`);
    const children = inline.children ?? [];
    // Drop the marker, and the line break after it.
    const first = children[0];
    if (first?.type === "text") {
      first.content = first.content.replace(/^\[![A-Za-z]+\][ \t]*/, "");
      if (first.content === "" && children[1]?.type === "softbreak") children.splice(0, 2);
      else if (first.content === "") children.splice(0, 1);
    }
    inline.content = inline.content.slice(match[0].length);
    const title = new state.Token("html_block", "", 0);
    title.content = `<p class="callout-title">${CALLOUTS[kind]}</p>\n`;
    tokens.splice(i + 1, 0, title);
    // A marker alone in its paragraph leaves it empty: drop the paragraph.
    if (children.length === 0) tokens.splice(i + 2, 3);
  }
}

/** A paragraph that is only `[toc]` becomes a list of the headings. */
function tableOfContents(state: StateCore) {
  const tokens = state.tokens;
  const headings: { level: number; id: string; text: string }[] = [];
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    if (t?.type === "heading_open") {
      headings.push({
        level: Number(t.tag.slice(1)),
        id: String(t.attrGet("id") ?? ""),
        text: tokens[i + 1]?.content ?? "",
      });
    }
  }
  for (let i = 1; i < tokens.length - 1; i++) {
    const inline = tokens[i];
    if (
      inline?.type !== "inline" ||
      inline.content.trim().toLowerCase() !== "[toc]" ||
      tokens[i - 1]?.type !== "paragraph_open"
    ) {
      continue;
    }
    const top = Math.min(...headings.map((h) => h.level));
    const items = headings
      .map(
        (h) =>
          `<li class="toc-${String(h.level - top + 1)}"><a href="#${state.md.utils.escapeHtml(h.id)}">${state.md.utils.escapeHtml(h.text)}</a></li>`,
      )
      .join("");
    const html = new state.Token("html_block", "", 0);
    html.content = `<nav class="toc" aria-label="Contents"><ul>${items}</ul></nav>\n`;
    tokens.splice(i - 1, 3, html);
  }
}

function build(): MarkdownIt {
  const md = markdownIt({ html: true, linkify: true, breaks: false });
  md.use(footnote).use(mark).use(emoji);
  md.core.ruler.push("heading_ids", headingIds);
  md.core.ruler.push("task_lists", taskLists);
  md.core.ruler.push("callouts", callouts);
  md.core.ruler.push("toc", tableOfContents);
  // Code blocks name their language, for the label shown over them.
  const fence = md.renderer.rules.fence;
  md.renderer.rules.fence = (tokens: Token[], idx, options, env, self) => {
    const lang = tokens[idx]?.info.trim().split(/\s+/)[0] ?? "";
    const html = fence
      ? fence(tokens, idx, options, env, self)
      : self.renderToken(tokens, idx, options);
    return lang === ""
      ? html
      : `<div class="code" data-lang="${md.utils.escapeHtml(lang)}">${html}</div>`;
  };
  return md;
}

const md = build();

let hooked = false;
function purify(html: string): string {
  if (!hooked) {
    hooked = true;
    // Links away from Papyrus open in a new tab, and give it nothing back.
    DOMPurify.addHook("afterSanitizeAttributes", (node) => {
      if (node.tagName === "A") {
        const href = node.getAttribute("href") ?? "";
        if (/^(https?:)?\/\//i.test(href)) {
          node.setAttribute("target", "_blank");
          node.setAttribute("rel", "noopener noreferrer");
        }
      }
    });
  }
  return DOMPurify.sanitize(html, {
    ADD_ATTR: ["target"],
    FORBID_TAGS: ["style", "form", "button", "textarea", "select"],
    FORBID_ATTR: ["style"],
  });
}

/** The Markdown as clean HTML. */
export function renderMarkdown(source: string): string {
  return purify(md.render(source));
}

/** How many words the text has, as it reads. */
export function wordCount(source: string): number {
  const text = md
    .render(source)
    .replace(/<[^>]*>/g, " ")
    .replace(/&[a-z#0-9]+;/gi, " ");
  return text.split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length;
}
