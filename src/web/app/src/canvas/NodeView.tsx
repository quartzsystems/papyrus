// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useMemo, useState, type CSSProperties, type PointerEvent } from "react";
import { renderMarkdown } from "../documents/markdown/render";
import {
  colorOf,
  DEFAULT_SHAPE,
  HANDLES,
  shapeDetail,
  shapePath,
  textInset,
  type CanvasNode,
  type Handle,
} from "./nodes";
import classes from "./CanvasNodes.module.css";
import { pictureUrl } from "./queries";

const DASHES = { solid: undefined, dashed: "8 6", dotted: "2 5", none: undefined } as const;

/** Where each handle sits on the node, as fractions of its sides. */
const AT: Record<Handle, { left: string; top: string; cursor: string }> = {
  nw: { left: "0%", top: "0%", cursor: "nwse-resize" },
  n: { left: "50%", top: "0%", cursor: "ns-resize" },
  ne: { left: "100%", top: "0%", cursor: "nesw-resize" },
  e: { left: "100%", top: "50%", cursor: "ew-resize" },
  se: { left: "100%", top: "100%", cursor: "nwse-resize" },
  s: { left: "50%", top: "100%", cursor: "ns-resize" },
  sw: { left: "0%", top: "100%", cursor: "nesw-resize" },
  w: { left: "0%", top: "50%", cursor: "ew-resize" },
};

/** One node, placed in canvas units. */
export function NodeView({
  node: n,
  editable,
  selected,
  resizable,
  editingText,
  onPointerDown,
  onDoubleClick,
  onHandleDown,
  onTextDone,
}: {
  node: CanvasNode;
  /** The canvas is being edited: the node can be picked up. */
  editable: boolean;
  selected: boolean;
  /** Its handles show: it is the only node selected. */
  resizable: boolean;
  /** Its text is being typed. */
  editingText: boolean;
  onPointerDown: (e: PointerEvent<HTMLDivElement>) => void;
  onDoubleClick: () => void;
  onHandleDown: (handle: Handle, e: PointerEvent<HTMLDivElement>) => void;
  /** The text as typed, once typing ends. */
  onTextDone: (text: string) => void;
}) {
  const color = colorOf(n.color ?? undefined);
  const outline = n.outline ?? "solid";
  const style: CSSProperties = {
    left: n.x,
    top: n.y,
    width: n.width,
    height: n.height,
  };
  const label =
    n.kind === "group"
      ? `Group ${n.text ?? ""}`
      : n.kind === "media"
        ? "Picture"
        : `Card ${(n.text ?? "").slice(0, 60)}`;
  return (
    <div
      className={classes.node}
      style={style}
      role="group"
      aria-label={label.trim()}
      aria-selected={editable ? selected : undefined}
      data-node={n.id}
      data-editable={editable || undefined}
      data-selected={selected || undefined}
      onPointerDown={onPointerDown}
      onDoubleClick={(e) => {
        e.stopPropagation();
        onDoubleClick();
      }}
    >
      {n.kind === "card" && <Card node={n} color={color} outline={outline} />}
      {n.kind === "group" && (
        <>
          <div
            className={classes.group}
            style={{
              borderStyle: outline === "none" ? "none" : outline,
              borderColor: color,
              backgroundColor: `color-mix(in srgb, ${color} 6%, transparent)`,
            }}
          />
          {!editingText && <div className={classes.groupTitle}>{n.text}</div>}
        </>
      )}
      {n.kind === "media" && n.attachment != null && (
        <img
          className={classes.media}
          src={pictureUrl(n.attachment)}
          alt=""
          draggable={false}
          style={
            outline === "none"
              ? undefined
              : { outline: `calc(0.09375rem * var(--mantine-scale)) ${outline} ${color}` }
          }
        />
      )}
      {editingText && (
        <TextEditor
          initial={n.text ?? ""}
          group={n.kind === "group"}
          onDone={onTextDone}
        />
      )}
      {resizable &&
        !editingText &&
        HANDLES.map((h) => (
          <div
            key={h}
            className={classes.handle}
            style={{ left: AT[h].left, top: AT[h].top, cursor: AT[h].cursor }}
            aria-hidden
            data-handle={h}
            onPointerDown={(e) => {
              e.stopPropagation();
              onHandleDown(h, e);
            }}
          />
        ))}
    </div>
  );
}

function Card({
  node: n,
  color,
  outline,
}: {
  node: CanvasNode;
  color: string;
  outline: "solid" | "dashed" | "dotted" | "none";
}) {
  const shape = n.shape ?? DEFAULT_SHAPE;
  const detail = shapeDetail(shape, n.width, n.height);
  const inset = textInset(shape);
  const html = useMemo(() => renderMarkdown(n.text ?? ""), [n.text]);
  const stroke = outline === "none" ? "none" : color;
  return (
    <>
      <svg
        className={classes.shape}
        viewBox={`0 0 ${String(n.width)} ${String(n.height)}`}
        preserveAspectRatio="none"
        aria-hidden
      >
        <path
          d={shapePath(shape, n.width, n.height)}
          fill={
            n.color == null
              ? "var(--mantine-color-body)"
              : `color-mix(in srgb, ${color} 18%, var(--mantine-color-body))`
          }
          stroke={stroke}
          strokeDasharray={DASHES[outline]}
        />
        {detail !== null && (
          <path d={detail} fill="none" stroke={stroke} strokeDasharray={DASHES[outline]} />
        )}
      </svg>
      <div
        className={classes.text}
        style={{
          inset: `${String(inset.y * 100)}% ${String(inset.x * 100)}%`,
          textAlign: n.align ?? "left",
        }}
        // Cleaned by renderMarkdown.
        dangerouslySetInnerHTML={{ __html: html }}
      />
    </>
  );
}

/** Typing a card's Markdown, or a group's title. Enter ends a title; Escape ends either. */
function TextEditor({
  initial,
  group,
  onDone,
}: {
  initial: string;
  group: boolean;
  onDone: (text: string) => void;
}) {
  const [text, setText] = useState(initial);
  const stop = (e: { stopPropagation: () => void }) => {
    e.stopPropagation();
  };
  if (group) {
    return (
      <input
        className={classes.groupTitleInput}
        aria-label="Group title"
        value={text}
        autoFocus
        onPointerDown={stop}
        onChange={(e) => {
          setText(e.currentTarget.value);
        }}
        onBlur={() => {
          onDone(text);
        }}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter" || e.key === "Escape") e.currentTarget.blur();
        }}
      />
    );
  }
  return (
    <textarea
      className={classes.editor}
      aria-label="Card text, in Markdown"
      value={text}
      autoFocus
      onFocus={(e) => {
        const end = e.currentTarget.value.length;
        e.currentTarget.setSelectionRange(end, end);
      }}
      onPointerDown={stop}
      onDoubleClick={stop}
      onChange={(e) => {
        setText(e.currentTarget.value);
      }}
      onBlur={() => {
        onDone(text);
      }}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Escape") e.currentTarget.blur();
      }}
    />
  );
}
