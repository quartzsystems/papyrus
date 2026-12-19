// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { TableTrProps } from "@mantine/core";
import { useState } from "react";
import classes from "./FolderTable.module.css";
import { isWithin, type TreeFolder } from "./tree";

/** What is being dragged: items (passwords or documents) and folders, by id. */
export interface Dragging {
  items: string[];
  folders: string[];
}

/** A row as drag and drop sees it. */
export type DragRow =
  | { kind: "folder"; id: string; name: string }
  | { kind: "item"; id: string; name: string; archived: boolean };

/** Whether what is dragged may go into folder `target`: not into itself or a folder inside it. */
export function canDropInto(
  folders: readonly TreeFolder[],
  dragging: Dragging,
  target: string,
): boolean {
  return dragging.folders.every((f) => !isWithin(folders, target, f));
}

interface Options<Row> {
  rows: readonly Row[];
  describe: (row: Row) => DragRow;
  /** Every folder, to know which are inside which. */
  folders: readonly TreeFolder[];
  /** Selection keys: an item's id, or "folder:" and a folder's id. */
  selected: ReadonlySet<string>;
  /** Whether rows may be dragged at all. */
  enabled: boolean;
  /** Plural noun for what is dragged, such as "documents". */
  noun: string;
  dragging: Dragging | null;
  onDraggingChange: (dragging: Dragging | null) => void;
  /** Something dropped on a folder. */
  onMove: (dragging: Dragging, folder: string) => void;
}

/**
 * Rows that drag: items, and folders (with what is selected, if they are), onto
 * folders. Returns each row's attributes for the table.
 */
export function useFolderDrag<Row>({
  rows,
  describe,
  folders,
  selected,
  enabled,
  noun,
  dragging,
  onDraggingChange,
  onMove,
}: Options<Row>): (row: Row) => TableTrProps & Record<`data-${string}`, string | boolean | undefined> {
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const key = (d: DragRow) => (d.kind === "folder" ? `folder:${d.id}` : d.id);
  const movable = (d: DragRow) => d.kind === "folder" || !d.archived;

  return (row) => {
    const d = describe(row);
    const isDragged =
      dragging !== null &&
      (d.kind === "folder" ? dragging.folders.includes(d.id) : dragging.items.includes(d.id));
    const drag: TableTrProps = !(enabled && movable(d))
      ? {}
      : {
          draggable: true,
          onDragStart: (e) => {
            // A selected row carries the whole selection with it.
            const carried = selected.has(key(d))
              ? rows.map(describe).filter((x) => selected.has(key(x)) && movable(x))
              : [d];
            const next: Dragging = {
              items: carried.flatMap((x) => (x.kind === "item" ? [x.id] : [])),
              folders: carried.flatMap((x) => (x.kind === "folder" ? [x.id] : [])),
            };
            e.dataTransfer.effectAllowed = "move";
            e.dataTransfer.setData(
              "text/plain",
              carried.length === 1 ? d.name : `${String(carried.length)} ${noun}`,
            );
            onDraggingChange(next);
          },
          onDragEnd: () => {
            onDraggingChange(null);
            setDropTarget(null);
          },
        };
    if (d.kind !== "folder") {
      return {
        ...drag,
        className: drag.draggable === true ? classes.draggable : undefined,
        "data-dragging": isDragged ? true : undefined,
      };
    }
    const id = d.id;
    const accepts = dragging !== null && canDropInto(folders, dragging, id);
    return {
      ...drag,
      className: [classes.folderRow, drag.draggable === true ? classes.draggable : ""].join(" "),
      "data-dragging": isDragged ? true : undefined,
      "data-drop-target": dropTarget === id && accepts ? true : undefined,
      onDragOver: (e) => {
        if (!accepts) return;
        e.preventDefault();
        e.dataTransfer.dropEffect = "move";
        setDropTarget(id);
      },
      onDragLeave: () => {
        setDropTarget((t) => (t === id ? null : t));
      },
      onDrop: (e) => {
        e.preventDefault();
        setDropTarget(null);
        if (dragging !== null && accepts) onMove(dragging, id);
        onDraggingChange(null);
      },
    };
  };
}
