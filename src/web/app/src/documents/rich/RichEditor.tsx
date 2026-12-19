// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Button, Group, Text, TextInput, Tooltip, Typography } from "@mantine/core";
import { Extension, type Editor } from "@tiptap/core";
import {
  EditorContent,
  NodeViewWrapper,
  ReactNodeViewRenderer,
  useEditor,
  useEditorState,
  type NodeViewProps,
} from "@tiptap/react";
import {
  IconColumnInsertLeft,
  IconColumnInsertRight,
  IconColumnRemove,
  IconExternalLink,
  IconLinkOff,
  IconPencil,
  IconRowInsertBottom,
  IconRowInsertTop,
  IconRowRemove,
  IconTableOff,
} from "@tabler/icons-react";
import { useEffect, useImperativeHandle, useRef, useState, type ReactNode, type Ref } from "react";
import type { BlockKind, EditorActions, ImageOptions, MarkKind } from "../editor/actions";
import * as cmd from "../editor/commands";
import type { Shortcut } from "../editor/MarkdownSource";
import { MarkdownView } from "../markdown/MarkdownView";
import { markdownToRich, richToMarkdown, type RichContent } from "./convert";
import { RawBlock, richExtensions } from "./schema";
import classes from "./Rich.module.css";

const EMPTY: cmd.Selection = { doc: "", from: 0, to: 0 };

/** The Markdown a block command writes on its own, for a raw block. */
function snippet(command: (sel: cmd.Selection) => cmd.Change): string {
  return command(EMPTY).insert.trim();
}

/** A raw block: its Markdown shown as it reads, to edit in the Markdown view. */
function RawBlockView({ node, extension, selected }: NodeViewProps) {
  const source = String(node.attrs.source ?? "");
  const onEdit = (extension.options as { onEdit?: () => void }).onEdit;
  return (
    <NodeViewWrapper className={classes.raw} data-selected={selected || undefined}>
      <div className={classes.rawBar} contentEditable={false}>
        <Text size="xs" c="dimmed">
          Markdown and HTML
        </Text>
        {onEdit !== undefined && (
          <Button
            size="compact-xs"
            variant="subtle"
            leftSection={<IconPencil aria-hidden size="0.75rem" />}
            onClick={onEdit}
          >
            Edit in Markdown
          </Button>
        )}
      </div>
      <div contentEditable={false}>
        <MarkdownView source={source} />
      </div>
    </NodeViewWrapper>
  );
}

/** The next footnote's number in the document. */
function nextFootnote(editor: Editor): number {
  const text = editor.state.doc.textBetween(0, editor.state.doc.content.size, "\n", (n) =>
    n.type.name === "rawBlock" ? String(n.attrs.source ?? "") : "",
  );
  const used = [...text.matchAll(/\[\^(\d+)\]/g)].map((m) => Number(m[1]));
  return (used.length === 0 ? 0 : Math.max(...used)) + 1;
}

function richActions(editor: Editor): EditorActions {
  const chain = () => editor.chain().focus();
  const raw = (source: string) =>
    chain().insertContent({ type: "rawBlock", attrs: { source } }).run();
  const marks: Record<MarkKind, () => boolean> = {
    bold: () => chain().toggleBold().run(),
    italic: () => chain().toggleItalic().run(),
    strike: () => chain().toggleStrike().run(),
    code: () => chain().toggleCode().run(),
    highlight: () => chain().toggleHighlight().run(),
    underline: () => chain().toggleUnderline().run(),
    superscript: () => chain().toggleSuperscript().run(),
    subscript: () => chain().toggleSubscript().run(),
    kbd: () => chain().toggleMark("kbd").run(),
  };
  const blocks: Record<BlockKind, () => boolean> = {
    quote: () => chain().toggleBlockquote().run(),
    codeblock: () => chain().toggleCodeBlock().run(),
    divider: () => chain().setHorizontalRule().run(),
    callout: () => raw(snippet((s) => cmd.callout(s))),
    details: () => raw(snippet(cmd.details)),
    toc: () => raw("[toc]"),
    html: () => raw(snippet(cmd.htmlBlock)),
    footnote: () => {
      const n = String(nextFootnote(editor));
      return chain()
        .insertContent({ type: "text", text: `[^${n}]` })
        .command(({ tr, state }) => {
          const note = state.schema.nodes.paragraph?.create(null, state.schema.text(`[^${n}]: Note.`));
          if (note === undefined) return false;
          tr.insert(tr.doc.content.size, note);
          return true;
        })
        .run();
    },
  };
  return {
    undo: () => chain().undo().run(),
    redo: () => chain().redo().run(),
    focus: () => chain().run(),
    selectedText: () => {
      const { from, to } = editor.state.selection;
      return editor.state.doc.textBetween(from, to, " ");
    },
    mark: (kind) => marks[kind](),
    clearFormatting: () => chain().unsetAllMarks().run(),
    heading: (level) =>
      level === 0
        ? chain().setParagraph().run()
        : chain()
            .setHeading({ level: level as 1 | 2 | 3 | 4 | 5 | 6 })
            .run(),
    list: (kind) =>
      kind === "bullet"
        ? chain().toggleBulletList().run()
        : kind === "numbered"
          ? chain().toggleOrderedList().run()
          : chain().toggleTaskList().run(),
    indent: (outdent) => {
      const item = editor.isActive("taskItem") ? "taskItem" : "listItem";
      return outdent
        ? chain().liftListItem(item).run()
        : chain().sinkListItem(item).run();
    },
    block: (kind) => blocks[kind](),
    link: (url, text) => {
      const { empty } = editor.state.selection;
      if (empty || (text !== undefined && text !== editor.state.doc.textBetween(editor.state.selection.from, editor.state.selection.to, " "))) {
        return chain()
          .insertContent({
            type: "text",
            text: text ?? url,
            marks: [{ type: "link", attrs: { href: url } }],
          })
          .run();
      }
      return chain().extendMarkRange("link").setLink({ href: url }).run();
    },
    image: (src, options: ImageOptions) => {
      // Markdown cannot size an image or caption it: that is HTML, kept raw.
      if (options.width !== undefined || (options.caption ?? "") !== "") {
        return raw(snippet((s) => cmd.image(s, src, options)));
      }
      return chain()
        .setImage({ src, alt: options.alt ?? "" })
        .run();
    },
    table: (rows, columns) =>
      chain().insertTable({ rows: rows + 1, cols: columns, withHeaderRow: true }).run(),
    text: (text) => chain().insertContent({ type: "text", text }).run(),
  };
}

/**
 * The rich view: the document as it reads, edited in place. It holds the
 * same Markdown as the other views; what it cannot edit stays raw, and
 * blocks it does not change are written back as they were.
 */
export function RichEditor({
  value,
  onChange,
  onHeading,
  onShortcut,
  onEditSource,
  actions,
}: {
  value: string;
  onChange: (markdown: string) => void;
  /** The heading level where the cursor is; 0 in a paragraph. */
  onHeading: (level: number) => void;
  onShortcut: (shortcut: Shortcut) => void;
  /** Switches to a view that shows the Markdown, for raw blocks. */
  onEditSource: () => void;
  actions: Ref<EditorActions | null>;
}) {
  const [initial] = useState(() => markdownToRich(value));
  const content = useRef<RichContent>(initial);
  const emitted = useRef(value);
  const callbacks = useRef({ onChange, onHeading, onShortcut, onEditSource });
  useEffect(() => {
    callbacks.current = { onChange, onHeading, onShortcut, onEditSource };
  });

  const [extensions] = useState(() => {
    const pass = (name: Shortcut) => () => {
      callbacks.current.onShortcut(name);
      return true;
    };
    const keys = Extension.create({
      name: "papyrusKeys",
      addKeyboardShortcuts() {
        return {
          "Mod-k": pass("link"),
          "Mod-Alt-m": pass("view"),
          "Mod-\\": () => this.editor.chain().unsetAllMarks().run(),
          "/": () => {
            const { $from, empty } = this.editor.state.selection;
            if (!empty || $from.parent.type.name !== "paragraph" || $from.parent.content.size > 0) {
              return false;
            }
            callbacks.current.onShortcut("slash");
            return true;
          },
        };
      },
    });
    const raw = RawBlock.extend({
      addOptions: () => ({
        onEdit: () => {
          callbacks.current.onEditSource();
        },
      }),
      addNodeView: () => ReactNodeViewRenderer(RawBlockView),
    });
    return richExtensions([raw, keys]);
  });

  const editor = useEditor({
    extensions,
    content: initial.doc,
    editorProps: {
      attributes: {
        "aria-label": "Rich text",
        "aria-multiline": "true",
        role: "textbox",
        class: classes.content ?? "",
      },
    },
    onUpdate: ({ editor: e }) => {
      const markdown = richToMarkdown(e.getJSON(), content.current.originals);
      emitted.current = markdown;
      callbacks.current.onChange(markdown);
    },
    onSelectionUpdate: ({ editor: e }) => {
      const level = [1, 2, 3, 4, 5, 6].find((l) => e.isActive("heading", { level: l })) ?? 0;
      callbacks.current.onHeading(level);
    },
  });

  // A new text from outside, such as a restored revision.
  useEffect(() => {
    if (value === emitted.current) return;
    const fresh = markdownToRich(value);
    content.current = fresh;
    emitted.current = value;
    editor.commands.setContent(fresh.doc, { emitUpdate: false });
  }, [value, editor]);

  useImperativeHandle(actions, () => richActions(editor), [editor]);

  return (
    <div className={classes.rich}>
      <ContextBar editor={editor} />
      <Typography>
        <EditorContent editor={editor} />
      </Typography>
    </div>
  );
}

/** What can be done to the link or table the cursor is in. */
function ContextBar({ editor }: { editor: Editor }) {
  const state = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      link: e.isActive("link") ? String(e.getAttributes("link").href ?? "") : null,
      table: e.isActive("table"),
      image: e.isActive("image") ? String(e.getAttributes("image").alt ?? "") : null,
    }),
  });
  if (state.link !== null) {
    return <LinkBar key={state.link} editor={editor} link={state.link} />;
  }
  if (state.image !== null) {
    return <ImageBar key={state.image} editor={editor} alt={state.image} />;
  }
  if (state.table) return <TableBar editor={editor} />;
  return null;
}

function LinkBar({ editor, link }: { editor: Editor; link: string }) {
  const [href, setHref] = useState(link);
  return (
      <Group gap="xs" className={classes.context} role="toolbar" aria-label="Link">
        <TextInput
          size="xs"
          aria-label="Link address"
          value={href}
          style={{ flex: 1 }}
          onChange={(e) => {
            setHref(e.currentTarget.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              editor.chain().focus().extendMarkRange("link").setLink({ href }).run();
            }
          }}
          onBlur={() => {
            if (href !== link && href.trim() !== "") {
              editor.chain().extendMarkRange("link").setLink({ href }).run();
            }
          }}
        />
        <Tooltip label="Open link" openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Open link"
            component="a"
            href={link}
            target="_blank"
            rel="noopener noreferrer"
          >
            <IconExternalLink aria-hidden size="1rem" />
          </ActionIcon>
        </Tooltip>
        <Tooltip label="Remove link" openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Remove link"
            onClick={() => editor.chain().focus().extendMarkRange("link").unsetLink().run()}
          >
            <IconLinkOff aria-hidden size="1rem" />
          </ActionIcon>
        </Tooltip>
      </Group>
  );
}

function ImageBar({ editor, alt: initial }: { editor: Editor; alt: string }) {
  const [alt, setAlt] = useState(initial);
  return (
      <Group gap="xs" className={classes.context} role="toolbar" aria-label="Image">
        <TextInput
          size="xs"
          aria-label="Alt text"
          placeholder="What the image shows"
          value={alt}
          style={{ flex: 1 }}
          onChange={(e) => {
            setAlt(e.currentTarget.value);
          }}
          onBlur={() => {
            editor.chain().updateAttributes("image", { alt }).run();
          }}
        />
        <Button
          size="compact-sm"
          variant="subtle"
          color="red"
          onClick={() => editor.chain().focus().deleteSelection().run()}
        >
          Remove
        </Button>
      </Group>
  );
}

function TableBar({ editor }: { editor: Editor }) {
    const tool = (label: string, icon: ReactNode, run: () => boolean) => (
      <Tooltip label={label} openDelay={400} key={label}>
        <ActionIcon variant="subtle" color="gray" aria-label={label} onClick={run}>
          {icon}
        </ActionIcon>
      </Tooltip>
    );
    const c = () => editor.chain().focus();
    return (
      <Group gap={2} className={classes.context} role="toolbar" aria-label="Table">
        {tool("Row above", <IconRowInsertTop aria-hidden size="1rem" />, () => c().addRowBefore().run())}
        {tool("Row below", <IconRowInsertBottom aria-hidden size="1rem" />, () => c().addRowAfter().run())}
        {tool("Column left", <IconColumnInsertLeft aria-hidden size="1rem" />, () => c().addColumnBefore().run())}
        {tool("Column right", <IconColumnInsertRight aria-hidden size="1rem" />, () => c().addColumnAfter().run())}
        {tool("Delete row", <IconRowRemove aria-hidden size="1rem" />, () => c().deleteRow().run())}
        {tool("Delete column", <IconColumnRemove aria-hidden size="1rem" />, () => c().deleteColumn().run())}
        {tool("Delete table", <IconTableOff aria-hidden size="1rem" />, () => c().deleteTable().run())}
      </Group>
    );
}
