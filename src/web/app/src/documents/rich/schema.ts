// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// What the rich view can hold: Markdown's own blocks and marks, the HTML
// marks the toolbar writes (<u>, <sup>, <sub>, <kbd>, <mark>), and a raw
// block for everything else, kept exactly as written.

import { Mark, Node, type Extensions } from "@tiptap/core";
import Highlight from "@tiptap/extension-highlight";
import Image from "@tiptap/extension-image";
import { TaskItem, TaskList } from "@tiptap/extension-list";
import { Subscript } from "@tiptap/extension-subscript";
import { Superscript } from "@tiptap/extension-superscript";
import { TableKit } from "@tiptap/extension-table";
import StarterKit from "@tiptap/starter-kit";

/** A keyboard key, `<kbd>`. */
export const Kbd = Mark.create({
  name: "kbd",
  parseHTML: () => [{ tag: "kbd" }],
  renderHTML: () => ["kbd", 0],
});

/**
 * Markdown or HTML the rich view does not edit, such as a callout, a
 * `<details>` section or an HTML block: shown as it reads, kept as written,
 * and edited in the Markdown view.
 */
export const RawBlock = Node.create({
  name: "rawBlock",
  group: "block",
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes: () => ({
    source: {
      default: "",
      parseHTML: (el: HTMLElement) => el.getAttribute("data-source") ?? "",
      renderHTML: (attrs: { source?: string }) => ({ "data-source": attrs.source ?? "" }),
    },
  }),
  parseHTML: () => [{ tag: "div[data-raw-markdown]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", { "data-raw-markdown": "", ...HTMLAttributes }],
});

/** The extensions of the rich view; `extra` adds or replaces some, by name. */
export function richExtensions(extra: Extensions = []): Extensions {
  const names = new Set(extra.map((e) => e.name));
  const base: Extensions = [
    StarterKit.configure({
      link: { openOnClick: false, autolink: true, linkOnPaste: true },
      heading: { levels: [1, 2, 3, 4, 5, 6] },
    }),
    Highlight,
    Subscript,
    Superscript,
    Kbd,
    TaskList,
    TaskItem.configure({ nested: true }),
    TableKit.configure({ table: { resizable: false } }),
    Image.configure({ inline: true }),
    RawBlock,
  ];
  return [...base.filter((e) => !names.has(e.name)), ...extra];
}
