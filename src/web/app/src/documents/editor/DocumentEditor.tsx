// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Text } from "@mantine/core";
import { useLocalStorage } from "@mantine/hooks";
import { useQueryClient } from "@tanstack/react-query";
import {
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type Ref,
} from "react";
import { queryKeys } from "../../api/queryKeys";
import { saveDraft, type DocumentContent } from "../queries";
import { MarkdownView } from "../markdown/MarkdownView";
import { wordCount } from "../markdown/render";
import { RichEditor } from "../rich/RichEditor";
import { sourceActions, type EditorActions } from "./actions";
import { headingAt, position } from "./commands";
import { MarkdownSource, type Shortcut, type SourceHandle } from "./MarkdownSource";
import { Toolbar, type EditorView } from "./Toolbar";
import classes from "./Editor.module.css";

/** How long typing pauses before the draft is saved. */
export const AUTOSAVE_MS = 1500;

export type SaveState =
  | { state: "saved"; at: string | null }
  | { state: "pending" }
  | { state: "saving" }
  | { state: "failed"; message: string };

/** What the page around the editor may ask of it. */
export interface EditorHandle {
  /** Saves what is typed now, if it is not saved yet. */
  flush: () => Promise<void>;
}

const VIEWS: EditorView[] = ["rich", "split", "markdown"];

/**
 * A written document's editor: the toolbar; the document as it reads (Rich),
 * its Markdown beside a preview (Split) or its Markdown alone; and a status
 * bar. Every view edits the same Markdown, which is saved as the draft a
 * moment after typing stops.
 */
export function DocumentEditor({
  organization,
  document,
  content,
  onSaveState,
  handle,
}: {
  /** The organization's short id. */
  organization: string;
  /** The document's id. */
  document: string;
  content: DocumentContent;
  onSaveState: (state: SaveState) => void;
  handle?: Ref<EditorHandle>;
}) {
  const queryClient = useQueryClient();
  const initial = content.draft ?? content.content;
  const [text, setText] = useState(initial);
  const [cursor, setCursor] = useState(0);
  const [stored, setView] = useLocalStorage<EditorView>({
    key: "papyrus.editor.view",
    defaultValue: "split",
  });
  const view = VIEWS.includes(stored) ? stored : "split";
  const [fullScreen, setFullScreen] = useState(false);
  const [insertOpened, setInsertOpened] = useState(false);
  const [linkOpened, setLinkOpened] = useState(false);
  const source = useRef<SourceHandle | null>(null);
  const rich = useRef<EditorActions | null>(null);
  // The source's actions, made once; the rich view gives its own.
  const markdownActions = useRef<EditorActions | null>(null);
  useEffect(() => {
    markdownActions.current = sourceActions(source);
  }, []);
  const actions = view === "rich" ? rich : markdownActions;
  const [richHeading, setRichHeading] = useState(0);

  // The text last sent, and the one the server keeps (its HTML cleaned).
  const sent = useRef(initial);
  const timer = useRef<number | null>(null);
  const saving = useRef<Promise<void> | null>(null);
  const latest = useRef(initial);

  const report = useRef(onSaveState);
  useEffect(() => {
    report.current = onSaveState;
  });

  const save = useCallback(async () => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
    // One save at a time; the next one starts from what is typed then.
    while (saving.current !== null) await saving.current;
    const now = latest.current;
    if (now === sent.current) {
      return;
    }
    report.current({ state: "saving" });
    const run = saveDraft(document, now).then(
      (fresh) => {
        sent.current = fresh.draft ?? fresh.content;
        // The server may have cleaned the HTML: show what it keeps, unless
        // more was typed meanwhile.
        if (latest.current === now && fresh.draft !== null && fresh.draft !== now) {
          setText(fresh.draft);
          latest.current = fresh.draft;
          sent.current = fresh.draft;
        }
        queryClient.setQueryData([...queryKeys.documentContent, document], fresh);
        void queryClient.invalidateQueries({ queryKey: queryKeys.documentDetails });
        report.current(
          latest.current === sent.current
            ? { state: "saved", at: fresh.draft_saved_at }
            : { state: "pending" },
        );
      },
      (e: unknown) => {
        report.current({
          state: "failed",
          message: e instanceof Error ? e.message : "The draft could not be saved.",
        });
        throw e;
      },
    );
    saving.current = run.finally(() => {
      saving.current = null;
    });
    await saving.current;
  }, [document, queryClient]);

  useImperativeHandle(handle, () => ({ flush: save }), [save]);

  // A new draft from elsewhere, such as a restored revision or a discard.
  useEffect(() => {
    const fresh = content.draft ?? content.content;
    if (fresh !== sent.current && saving.current === null && timer.current === null) {
      sent.current = fresh;
      latest.current = fresh;
      setText(fresh);
    }
  }, [content.draft, content.content]);

  // Saves what is left when the editor goes away.
  useEffect(
    () => () => {
      if (timer.current !== null) void save();
    },
    [save],
  );

  const onChange = (next: string) => {
    setText(next);
    latest.current = next;
    if (next === sent.current) {
      if (timer.current !== null) window.clearTimeout(timer.current);
      timer.current = null;
      report.current({ state: "saved", at: content.draft_saved_at });
      return;
    }
    report.current({ state: "pending" });
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      timer.current = null;
      save().catch(() => undefined);
    }, AUTOSAVE_MS);
  };

  const onShortcut = (sc: Shortcut) => {
    const a = actions.current;
    if (a === null) return;
    switch (sc) {
      case "bold":
      case "italic":
      case "strike":
      case "code":
      case "underline":
        a.mark(sc);
        break;
      case "clear":
        a.clearFormatting();
        break;
      case "link":
        setLinkOpened(true);
        break;
      case "bullet":
      case "numbered":
      case "task":
        a.list(sc);
        break;
      case "quote":
      case "codeblock":
        a.block(sc);
        break;
      case "indent":
      case "outdent":
        a.indent(sc === "outdent");
        break;
      case "view":
        setView(VIEWS[(VIEWS.indexOf(view) + 1) % VIEWS.length] ?? "split");
        break;
      case "slash":
        setInsertOpened(true);
        break;
      default:
        a.heading(Number(sc.slice("heading".length)));
    }
  };

  const words = useMemo(() => wordCount(text), [text]);
  const at = position(text, Math.min(cursor, text.length));

  return (
    <div className={classes.editor} data-full-screen={fullScreen || undefined}>
      <Toolbar
        source={actions}
        organization={organization}
        document={document}
        view={view}
        onView={(v) => {
          if (VIEWS.includes(v)) setView(v);
        }}
        fullScreen={fullScreen}
        onFullScreen={setFullScreen}
        headingLevel={view === "rich" ? richHeading : headingAt(text, Math.min(cursor, text.length))}
        readOnly={false}
        insertOpened={insertOpened}
        onInsertOpened={setInsertOpened}
        linkOpened={linkOpened}
        onLinkOpened={setLinkOpened}
      />
      <div className={classes.panes} data-split={view === "split" || undefined}>
        <div className={classes.pane}>
          {view === "rich" ? (
            <RichEditor
              value={text}
              onChange={onChange}
              onHeading={setRichHeading}
              onShortcut={onShortcut}
              onEditSource={() => {
                setView("split");
              }}
              actions={rich}
            />
          ) : (
            <MarkdownSource
              label="Markdown"
              value={text}
              onChange={onChange}
              onCursor={setCursor}
              onShortcut={onShortcut}
              handle={source}
            />
          )}
        </div>
        {view === "split" && (
          <div className={classes.pane} aria-label="Split preview">
            <div className={classes.preview}>
              <MarkdownView source={text} />
            </div>
          </div>
        )}
      </div>
      <div className={classes.status}>
        <Text span size="xs">
          Saved as Markdown. HTML is allowed and cleaned on save.
        </Text>
        <div className={classes.statusEnd}>
          <span>
            {words} {words === 1 ? "word" : "words"}
          </span>
          {view !== "rich" && (
            <span>
              Line {at.line}, column {at.column}
            </span>
          )}
        </div>
      </div>
    </div>
  );
}
