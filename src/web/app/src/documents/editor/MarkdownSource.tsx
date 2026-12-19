// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { defaultKeymap, history, historyKeymap, redo, undo } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import {
  drawSelection,
  EditorView,
  highlightActiveLine,
  keymap,
  lineNumbers,
  placeholder,
  type KeyBinding,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { useEffect, useRef, type Ref } from "react";
import { useImperativeHandle } from "react";
import type { Change, Selection } from "./commands";
import classes from "./Editor.module.css";

/** What the toolbar may do to the source. */
export interface SourceHandle {
  /** Applies a command to the selection, as one step to undo. */
  apply: (command: (sel: Selection) => Change) => void;
  undo: () => void;
  redo: () => void;
  focus: () => void;
  selection: () => Selection;
}

/** A keyboard shortcut the editor passes on: each names a toolbar command. */
export type Shortcut =
  | "bold"
  | "italic"
  | "strike"
  | "code"
  | "underline"
  | "clear"
  | "link"
  | "bullet"
  | "numbered"
  | "task"
  | "quote"
  | "codeblock"
  | "indent"
  | "outdent"
  | "view"
  | "slash"
  | `heading${0 | 1 | 2 | 3 | 4 | 5 | 6}`;

const SHORTCUTS: [string, Shortcut][] = [
  ["Mod-b", "bold"],
  ["Mod-i", "italic"],
  ["Mod-Shift-x", "strike"],
  ["Mod-e", "code"],
  ["Mod-u", "underline"],
  ["Mod-\\", "clear"],
  ["Mod-k", "link"],
  ["Mod-Shift-8", "bullet"],
  ["Mod-Shift-7", "numbered"],
  ["Mod-Shift-9", "task"],
  ["Mod-Shift-b", "quote"],
  ["Mod-Alt-c", "codeblock"],
  ["Mod-Alt-m", "view"],
  ["Mod-Alt-0", "heading0"],
  ["Mod-Alt-1", "heading1"],
  ["Mod-Alt-2", "heading2"],
  ["Mod-Alt-3", "heading3"],
  ["Mod-Alt-4", "heading4"],
  ["Mod-Alt-5", "heading5"],
  ["Mod-Alt-6", "heading6"],
];

/** Markdown marks dimmed, headings and links in the primary color, HTML tinted. */
const highlight = HighlightStyle.define([
  { tag: tags.heading, fontWeight: "700", color: "var(--mantine-primary-color-4)" },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  { tag: [tags.link, tags.url], color: "var(--mantine-color-blue-4)" },
  { tag: tags.monospace, color: "var(--mantine-color-yellow-4)" },
  { tag: tags.quote, color: "var(--mantine-color-dimmed)" },
  { tag: [tags.processingInstruction, tags.contentSeparator], color: "var(--mantine-color-dimmed)" },
  { tag: [tags.tagName, tags.angleBracket], color: "var(--mantine-color-orange-4)" },
  { tag: tags.attributeName, color: "var(--mantine-color-grape-4)" },
  { tag: tags.attributeValue, color: "var(--mantine-color-teal-4)" },
  { tag: tags.comment, color: "var(--mantine-color-dimmed)", fontStyle: "italic" },
]);

const theme = EditorView.theme(
  {
    "&": {
      height: "100%",
      backgroundColor: "transparent",
      color: "var(--mantine-color-text)",
      fontSize: "var(--mantine-font-size-sm)",
    },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": {
      fontFamily: "var(--mantine-font-family-monospace)",
      lineHeight: "1.6",
    },
    ".cm-content": { padding: "var(--mantine-spacing-md) 0" },
    ".cm-line": { padding: "0 var(--mantine-spacing-md)" },
    ".cm-gutters": {
      backgroundColor: "transparent",
      color: "var(--mantine-color-dimmed)",
      border: "none",
    },
    ".cm-activeLine": { backgroundColor: "var(--mantine-color-default-hover)" },
    ".cm-cursor": { borderLeftColor: "var(--mantine-color-text)" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
      backgroundColor: "var(--mantine-primary-color-light)",
    },
  },
  { dark: true },
);

/**
 * The Markdown itself, in CodeMirror: line numbers, syntax colors, undo, and
 * the toolbar's shortcuts (passed on to `onShortcut`). `value` replaces the
 * text only when it differs from what was typed.
 */
export function MarkdownSource({
  value,
  onChange,
  onCursor,
  onShortcut,
  label,
  readOnly = false,
  handle,
}: {
  value: string;
  onChange: (text: string) => void;
  onCursor?: (at: number) => void;
  onShortcut?: (shortcut: Shortcut) => void;
  label: string;
  readOnly?: boolean;
  handle?: Ref<SourceHandle>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  // The latest callbacks, for the editor made once.
  const callbacks = useRef({ onChange, onCursor, onShortcut });
  useEffect(() => {
    callbacks.current = { onChange, onCursor, onShortcut };
  });

  useEffect(() => {
    if (host.current === null) return;
    const shortcut = (name: Shortcut): KeyBinding["run"] =>
      () => {
        if (callbacks.current.onShortcut === undefined) return false;
        callbacks.current.onShortcut(name);
        return true;
      };
    const keys: KeyBinding[] = SHORTCUTS.map(([key, name]) => ({
      key,
      run: shortcut(name),
      preventDefault: true,
    }));
    // Tab nests list items; elsewhere it leaves the editor, as it should.
    const inList = (state: EditorState) =>
      /^\s*([-*+]|\d+[.)])\s/.test(state.doc.lineAt(state.selection.main.head).text);
    keys.push(
      {
        key: "Tab",
        run: (v) => inList(v.state) && (shortcut("indent")?.(v) ?? false),
      },
      {
        key: "Shift-Tab",
        run: (v) => inList(v.state) && (shortcut("outdent")?.(v) ?? false),
      },
      {
        // "/" on an empty line opens the Insert list.
        key: "/",
        run: (v) => {
          const line = v.state.doc.lineAt(v.state.selection.main.head);
          return line.text.trim() === "" && (shortcut("slash")?.(v) ?? false);
        },
      },
    );
    const v = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: value,
        extensions: [
          lineNumbers(),
          history(),
          drawSelection(),
          highlightActiveLine(),
          EditorView.lineWrapping,
          markdown({ base: markdownLanguage }),
          syntaxHighlighting(highlight),
          theme,
          placeholder("Write in Markdown. HTML is allowed."),
          EditorState.readOnly.of(readOnly),
          EditorView.contentAttributes.of({ "aria-label": label, "aria-multiline": "true" }),
          keymap.of([...keys, ...defaultKeymap, ...historyKeymap]),
          EditorView.updateListener.of((u) => {
            if (u.docChanged) callbacks.current.onChange(u.state.doc.toString());
            if (u.docChanged || u.selectionSet) {
              callbacks.current.onCursor?.(u.state.selection.main.head);
            }
          }),
        ],
      }),
    });
    view.current = v;
    return () => {
      v.destroy();
      view.current = null;
    };
    // The editor is made once; `value` is followed below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [label, readOnly]);

  // A new text from outside, such as a restored revision.
  useEffect(() => {
    const v = view.current;
    if (v === null) return;
    const now = v.state.doc.toString();
    if (now !== value) {
      v.dispatch({ changes: { from: 0, to: now.length, insert: value } });
    }
  }, [value]);

  useImperativeHandle(
    handle,
    () => ({
      apply: (command) => {
        const v = view.current;
        if (v === null) return;
        const { from, to } = v.state.selection.main;
        const c = command({ doc: v.state.doc.toString(), from, to });
        v.dispatch({
          changes: { from: c.from, to: c.to, insert: c.insert },
          selection: { anchor: c.anchor, head: c.head },
          scrollIntoView: true,
          userEvent: "input",
        });
        v.focus();
      },
      undo: () => {
        if (view.current !== null) undo(view.current);
      },
      redo: () => {
        if (view.current !== null) redo(view.current);
      },
      focus: () => {
        view.current?.focus();
      },
      selection: () => {
        const v = view.current;
        if (v === null) return { doc: value, from: value.length, to: value.length };
        const { from, to } = v.state.selection.main;
        return { doc: v.state.doc.toString(), from, to };
      },
    }),
    [value],
  );

  return <div ref={host} className={classes.source} />;
}
