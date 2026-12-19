// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  useMemo,
  useState,
  type CSSProperties,
  type PointerEvent,
} from "react";
import { IconCircleMinus, IconCirclePlus } from "@tabler/icons-react";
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

const DASHES = {
  solid: undefined,
  dashed: "8 6",
  dotted: "2 5",
  none: undefined,
} as const;

/** Where each grip sits: along a whole side, or over a corner. */
const AT: Record<Handle, CSSProperties> = {
  nw: { left: 0, top: 0, cursor: "nwse-resize" },
  n: { left: "50%", top: 0, width: "100%", cursor: "ns-resize" },
  ne: { left: "100%", top: 0, cursor: "nesw-resize" },
  e: { left: "100%", top: "50%", height: "100%", cursor: "ew-resize" },
  se: { left: "100%", top: "100%", cursor: "nwse-resize" },
  s: { left: "50%", top: "100%", width: "100%", cursor: "ns-resize" },
  sw: { left: 0, top: "100%", cursor: "nesw-resize" },
  w: { left: 0, top: "50%", height: "100%", cursor: "ew-resize" },
};

/** One node, placed in canvas units. */
export function NodeView({
  node: n,
  editable,
  selected,
  resizable,
  editingText,
  collapsed,
  onPointerDown,
  onDoubleClick,
  onHandleDown,
  onTextDone,
  onToggle,
}: {
  node: CanvasNode;
  /** The canvas is being edited: the node can be picked up. */
  editable: boolean;
  selected: boolean;
  /** Its handles show: it is the only node selected. */
  resizable: boolean;
  /** Its text is being typed. */
  editingText: boolean;
  /** A group folded down to its title. */
  collapsed: boolean;
  onPointerDown: (e: PointerEvent<HTMLDivElement>) => void;
  onDoubleClick: () => void;
  onHandleDown: (handle: Handle, e: PointerEvent<HTMLDivElement>) => void;
  /** The text as typed, once typing ends. */
  onTextDone: (text: string) => void;
  /** Folds or unfolds a group. */
  onToggle: () => void;
}) {
  const color = colorOf(n.color ?? undefined);
  const outline = n.outline ?? "solid";
  const style: CSSProperties = {
    left: n.x,
    top: n.y,
    width: n.width,
    height: collapsed ? 0 : n.height,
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
      {n.kind === "card" && (
        <Card node={n} color={color} outline={outline} selected={selected} />
      )}
      {n.kind === "group" && (
        <>
          {!collapsed && (
            <div
              className={classes.group}
              data-selected={selected || undefined}
              style={{
                borderStyle:
                  outline === "none" && !selected
                    ? "none"
                    : outline === "none"
                      ? "solid"
                      : outline,
                borderColor: selected
                  ? undefined
                  : n.color == null
                    ? undefined
                    : color,
                backgroundColor:
                  n.color == null
                    ? undefined
                    : `color-mix(in srgb, ${color} 8%, transparent)`,
              }}
            />
          )}
          <div className={classes.groupHead}>
            <button
              type="button"
              className={classes.groupToggle}
              aria-label={collapsed ? "Expand group" : "Collapse group"}
              aria-expanded={!collapsed}
              onPointerDown={(e) => {
                e.stopPropagation();
              }}
              onDoubleClick={(e) => {
                e.stopPropagation();
              }}
              onClick={(e) => {
                e.stopPropagation();
                onToggle();
              }}
            >
              {collapsed ? (
                <IconCirclePlus aria-hidden size="1rem" stroke={1.5} />
              ) : (
                <IconCircleMinus aria-hidden size="1rem" stroke={1.5} />
              )}
            </button>
            {!editingText && (
              <div
                className={classes.groupTitle}
                data-selected={selected || undefined}
              >
                {n.text === undefined || n.text === ""
                  ? "Untitled group"
                  : n.text}
              </div>
            )}
          </div>
        </>
      )}
      {n.kind === "media" && n.attachment != null && (
        <img
          className={classes.media}
          src={pictureUrl(n.attachment)}
          alt=""
          draggable={false}
          style={
            selected
              ? {
                  outline:
                    "calc(0.125rem * var(--mantine-scale)) solid var(--mantine-primary-color-filled)",
                }
              : outline === "none"
                ? undefined
                : {
                    outline: `calc(0.09375rem * var(--mantine-scale)) ${outline} ${color}`,
                  }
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
        !collapsed &&
        HANDLES.map((h) => (
          <div
            key={h}
            className={classes.handle}
            data-side={h.length === 1 || undefined}
            style={AT[h]}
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
  selected,
}: {
  node: CanvasNode;
  color: string;
  outline: "solid" | "dashed" | "dotted" | "none";
  /** Drawn round its own outline in the selection colour. */
  selected: boolean;
}) {
  const shape = n.shape ?? DEFAULT_SHAPE;
  const detail = shapeDetail(shape, n.width, n.height);
  const inset = textInset(shape);
  const html = useMemo(() => renderMarkdown(n.text ?? ""), [n.text]);
  const stroke = selected
    ? "var(--mantine-primary-color-filled)"
    : outline === "none"
      ? "none"
      : color;
  const dash = selected ? undefined : DASHES[outline];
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
          strokeDasharray={dash}
          data-selected={selected || undefined}
        />
        {detail !== null && (
          <path
            d={detail}
            fill="none"
            stroke={stroke}
            strokeDasharray={dash}
            data-selected={selected || undefined}
          />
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
