// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { describe, expect, it } from "vitest";
import {
  callout,
  clearFormatting,
  footnote,
  heading,
  headingAt,
  image,
  indent,
  insertBlock,
  list,
  position,
  quote,
  table,
  wrap,
  type Change,
  type Selection,
} from "./commands";

/** The text after a change, with the selection marked by [ and ]. */
function apply(sel: Selection, c: Change): string {
  const doc = sel.doc.slice(0, c.from) + c.insert + sel.doc.slice(c.to);
  return `${doc.slice(0, c.anchor)}[${doc.slice(c.anchor, c.head)}]${doc.slice(c.head)}`;
}

/** A selection written with [ and ] in the text. */
function sel(marked: string): Selection {
  const from = marked.indexOf("[");
  const to = marked.indexOf("]") - 1;
  return { doc: marked.replace("[", "").replace("]", ""), from, to };
}

describe("editing commands", () => {
  it("wraps and unwraps inline marks", () => {
    expect(apply(sel("a [word] b"), wrap(sel("a [word] b"), "**", "**"))).toBe("a **[word]** b");
    expect(apply(sel("a **[word]** b"), wrap(sel("a **[word]** b"), "**", "**"))).toBe(
      "a [word] b",
    );
    expect(apply(sel("a [] b"), wrap(sel("a [] b"), "`", "`", "code"))).toBe("a `[code]` b");
  });

  it("sets headings and reads them back", () => {
    const s = sel("## Ti[]tle");
    expect(apply(s, heading(s, 3))).toBe("### Ti[]tle");
    expect(apply(s, heading(s, 0))).toBe("Ti[]tle");
    expect(headingAt("x\n### Steps", 4)).toBe(3);
  });

  it("makes lists, switches their kind, and undoes them", () => {
    const s = sel("[one\ntwo]");
    expect(apply(s, list(s, "numbered"))).toBe("[1. one\n2. two]");
    const b = sel("[- one\n- two]");
    expect(apply(b, list(b, "task"))).toBe("[- [ ] one\n- [ ] two]");
    expect(apply(b, list(b, "bullet"))).toBe("[one\ntwo]");
  });

  it("quotes, indents and outdents lines", () => {
    const s = sel("[a\nb]");
    expect(apply(s, quote(s))).toBe("[> a\n> b]");
    const l = sel("- a[]");
    expect(apply(l, indent(l))).toBe("    - a[]");
    const n = sel("    - a[]");
    expect(apply(n, indent(n, true))).toBe("- a[]");
  });

  it("puts blocks on lines of their own", () => {
    const s = sel("text[]");
    expect(apply(s, insertBlock(s, "---"))).toBe("text\n\n---[]\n");
    const c = sel("[]");
    expect(apply(c, callout(c))).toBe("> [!NOTE]\n> [Text]\n");
    expect(apply(c, table(c, 1, 2))).toBe(
      "| [Heading 1] | Heading 2 |\n| --- | --- |\n|     |     |\n",
    );
  });

  it("sizes an image with an img tag", () => {
    const s = sel("[]");
    expect(apply(s, image(s, "/a.png", { alt: "Rack" }))).toBe("![Rack](/a.png)[]");
    expect(apply(s, image(s, "/a.png", { alt: "Rack", width: 300 }))).toBe(
      '<img src="/a.png" alt="Rack" width="300">[]\n',
    );
  });

  it("adds footnotes at the end", () => {
    const s = sel("See[] this.\n");
    expect(apply(s, footnote(s))).toBe("See[^1] this.\n\n[^1]: [Note.]\n");
  });

  it("clears formatting", () => {
    const s = sel("[**a** <u>b</u> `c` ==d==]");
    expect(apply(s, clearFormatting(s))).toBe("[a b c d]");
  });

  it("tells the line and column", () => {
    expect(position("ab\ncde", 5)).toEqual({ line: 2, column: 3 });
  });
});
