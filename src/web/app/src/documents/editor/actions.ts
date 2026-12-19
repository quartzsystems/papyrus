// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// What the toolbar asks of an editor, whichever view it is: the Markdown
// source writes Markdown for each (see commands.ts); the rich view applies
// marks and nodes, and keeps what it cannot show as raw Markdown.

import type { RefObject } from "react";
import * as cmd from "./commands";
import type { SourceHandle } from "./MarkdownSource";

export type MarkKind =
  | "bold"
  | "italic"
  | "strike"
  | "code"
  | "highlight"
  | "underline"
  | "superscript"
  | "subscript"
  | "kbd";

export type BlockKind =
  | "quote"
  | "codeblock"
  | "callout"
  | "divider"
  | "details"
  | "toc"
  | "footnote"
  | "html";

export interface ImageOptions {
  alt?: string;
  width?: number;
  caption?: string;
}

export interface EditorActions {
  undo: () => void;
  redo: () => void;
  focus: () => void;
  /** What is selected, as text. */
  selectedText: () => string;
  mark: (kind: MarkKind) => void;
  clearFormatting: () => void;
  /** 0 makes a paragraph. */
  heading: (level: number) => void;
  list: (kind: cmd.ListKind) => void;
  indent: (outdent: boolean) => void;
  block: (kind: BlockKind) => void;
  link: (url: string, text?: string) => void;
  image: (src: string, options: ImageOptions) => void;
  table: (rows: number, columns: number) => void;
  text: (text: string) => void;
}

const WRAPS: Record<MarkKind, [string, string, string?]> = {
  bold: ["**", "**"],
  italic: ["*", "*"],
  strike: ["~~", "~~"],
  code: ["`", "`", "code"],
  highlight: ["==", "=="],
  underline: ["<u>", "</u>"],
  superscript: ["<sup>", "</sup>"],
  subscript: ["<sub>", "</sub>"],
  kbd: ["<kbd>", "</kbd>", "Ctrl"],
};

/** The toolbar's actions on the Markdown source. */
export function sourceActions(source: RefObject<SourceHandle | null>): EditorActions {
  const apply = (command: (sel: cmd.Selection) => cmd.Change) => {
    source.current?.apply(command);
  };
  return {
    undo: () => source.current?.undo(),
    redo: () => source.current?.redo(),
    focus: () => source.current?.focus(),
    selectedText: () => {
      const sel = source.current?.selection();
      return sel === undefined ? "" : sel.doc.slice(sel.from, sel.to);
    },
    mark: (kind) => {
      const [before, after, placeholder] = WRAPS[kind];
      apply((s) => cmd.wrap(s, before, after, placeholder));
    },
    clearFormatting: () => {
      apply(cmd.clearFormatting);
    },
    heading: (level) => {
      apply((s) => cmd.heading(s, level));
    },
    list: (kind) => {
      apply((s) => cmd.list(s, kind));
    },
    indent: (outdent) => {
      apply((s) => cmd.indent(s, outdent));
    },
    block: (kind) => {
      switch (kind) {
        case "quote":
          apply(cmd.quote);
          break;
        case "codeblock":
          apply((s) => cmd.codeBlock(s));
          break;
        case "callout":
          apply((s) => cmd.callout(s));
          break;
        case "divider":
          apply((s) => cmd.insertBlock(s, "---"));
          break;
        case "details":
          apply(cmd.details);
          break;
        case "toc":
          apply((s) => cmd.insertBlock(s, "[toc]"));
          break;
        case "footnote":
          apply(cmd.footnote);
          break;
        case "html":
          apply(cmd.htmlBlock);
          break;
      }
    },
    link: (url, text) => {
      apply((s) => cmd.link(s, url, text));
    },
    image: (src, options) => {
      apply((s) => cmd.image(s, src, options));
    },
    table: (rows, columns) => {
      apply((s) => cmd.table(s, rows, columns));
    },
    text: (text) => {
      apply((s) => cmd.insertText(s, text));
    },
  };
}
