// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Group, Loader, Menu, Text } from "@mantine/core";
import { useLocalStorage } from "@mantine/hooks";
import { useQueryClient } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconArrowBackUp,
  IconBoxMultiple,
  IconCheck,
  IconClipboard,
  IconFile,
  IconGridDots,
  IconLayoutAlignMiddle,
  IconPhoto,
} from "@tabler/icons-react";
import {
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type ReactNode,
} from "react";
import { queryKeys } from "../api/queryKeys";
import { Canvas, type CanvasHelpers } from "./Canvas";
import { AddMediaModal } from "./AddMediaModal";
import classes from "./CanvasNodes.module.css";
import {
  alignGuides,
  arrange,
  between,
  bounds,
  copiedNodes,
  copyText,
  directMembers,
  drawOrder,
  fitAround,
  hiddenIds,
  intersects,
  moving,
  newCard,
  newGroup,
  newId,
  pasted,
  inside,
  rectOf,
  resize,
  SNAP_DISTANCE,
  snapMove,
  type Arrangement,
  type CanvasNode,
  type Guide,
  type Handle,
  type Rect,
} from "./nodes";
import { NodeToolbar, type NodePatch } from "./NodeToolbar";
import { NodeView } from "./NodeView";
import { saveCanvas, uploadPicture, type Attachment } from "./queries";
import { toWorld, type Point } from "./viewport";

/** How tall a folded group's title is, in canvas units, for picking it out. */
const FOLDED_HEIGHT = 40;

/** Where a node can be picked: a folded group is only its title. */
const hitRect = (n: CanvasNode, folded: boolean): Rect =>
  folded
    ? { x: n.x, y: n.y - FOLDED_HEIGHT, width: n.width, height: FOLDED_HEIGHT }
    : rectOf(n);

/** How long after the last change it is saved. */
export const SAVE_MS = 800;
/** How many steps Undo goes back. */
const HISTORY = 100;

type SaveState = "saved" | "saving" | "failed";

/** A gesture in progress: moving nodes, or resizing one. */
type Gesture =
  | {
      kind: "move";
      pointer: number;
      start: Point;
      origin: Map<string, Point>;
      box: Rect;
      others: Rect[];
      clicked: string;
      wasSelected: boolean;
      moved: boolean;
    }
  | {
      kind: "resize";
      pointer: number;
      start: Point;
      id: string;
      from: Rect;
      handle: Handle;
    };

/**
 * A canvas and what it holds. While `editing`, nodes can be added from the
 * right-click menu, picked up, resized from any side or corner, and typed
 * into; changes save a moment after they are made.
 */
export function CanvasEditor({
  documentId,
  label,
  initial,
  editing,
  children,
}: {
  documentId: string;
  label: string;
  initial: readonly CanvasNode[];
  editing: boolean;
  /** The title and buttons over the canvas. */
  children?: ReactNode;
}) {
  const queryClient = useQueryClient();
  const [nodes, setNodes] = useState<CanvasNode[]>(() => [...initial]);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [typing, setTyping] = useState<string | null>(null);
  const [menu, setMenu] = useState<{
    at: Point;
    screen: { x: number; y: number };
  } | null>(null);
  const [media, setMedia] = useState<Point | null>(null);
  const [saveState, setSaveState] = useState<SaveState>("saved");
  const [snapGrid, setSnapGrid] = useLocalStorage({
    key: "papyrus.canvas.snapToGrid",
    defaultValue: true,
    getInitialValueInEffect: false,
  });
  const [snapObjects, setSnapObjects] = useLocalStorage({
    key: "papyrus.canvas.snapToObjects",
    defaultValue: true,
    getInitialValueInEffect: false,
  });

  // History: what the canvas was before each change, and what Undo took back.
  const past = useRef<CanvasNode[][]>([]);
  const future = useRef<CanvasNode[][]>([]);
  const [historyLength, setHistoryLength] = useState(0);
  // A node is being moved or resized: the toolbar keeps out of the way.
  const [dragging, setDragging] = useState(false);
  // What the node being moved lines up with.
  const [guides, setGuides] = useState<Guide[]>([]);
  // Groups folded or unfolded by someone only reading the canvas: not saved.
  const [folds, setFolds] = useState<ReadonlyMap<string, boolean>>(new Map());
  const nodesNow = useRef(nodes);
  useEffect(() => {
    nodesNow.current = nodes;
  }, [nodes]);

  const gesture = useRef<Gesture | null>(null);
  const before = useRef<CanvasNode[] | null>(null);
  const helpersNow = useRef<CanvasHelpers | null>(null);

  // Saving: a moment after the last change, and at once on leaving.
  const dirty = useRef(false);
  const timer = useRef<number | undefined>(undefined);
  const save = () => {
    window.clearTimeout(timer.current);
    if (!dirty.current) return;
    dirty.current = false;
    setSaveState("saving");
    const sent = nodesNow.current;
    saveCanvas(documentId, sent).then(
      (view) => {
        queryClient.setQueryData([...queryKeys.canvases, documentId], view);
        void queryClient.invalidateQueries({
          queryKey: queryKeys.documentDetails,
        });
        setSaveState(dirty.current ? "saving" : "saved");
      },
      () => {
        dirty.current = true;
        setSaveState("failed");
      },
    );
  };
  const saveRef = useRef(save);
  useEffect(() => {
    saveRef.current = save;
  });
  const changed = () => {
    dirty.current = true;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      saveRef.current();
    }, SAVE_MS);
  };
  useEffect(
    () => () => {
      saveRef.current();
    },
    [],
  );
  // Done (leaving edit) saves what is pending at once.
  useEffect(() => {
    if (!editing) saveRef.current();
  }, [editing]);

  /** A change Undo can take back. */
  const commit = (next: CanvasNode[]) => {
    past.current = [...past.current, nodesNow.current].slice(-HISTORY);
    future.current = [];
    setHistoryLength(past.current.length);
    nodesNow.current = next;
    setNodes(next);
    changed();
  };
  /** A step of a gesture: kept in history once, when the gesture ends. */
  const live = (next: CanvasNode[]) => {
    before.current ??= nodesNow.current;
    nodesNow.current = next;
    setNodes(next);
    changed();
  };
  const endGesture = () => {
    const start = before.current;
    before.current = null;
    if (start === null) return;
    past.current = [...past.current, start].slice(-HISTORY);
    future.current = [];
    setHistoryLength(past.current.length);
  };
  const undo = () => {
    const prev = past.current.at(-1);
    if (prev === undefined) return;
    past.current = past.current.slice(0, -1);
    future.current = [...future.current, nodesNow.current];
    setHistoryLength(past.current.length);
    nodesNow.current = prev;
    setNodes(prev);
    setSelected(
      (s) => new Set([...s].filter((id) => prev.some((n) => n.id === id))),
    );
    changed();
  };
  const redo = () => {
    const next = future.current.at(-1);
    if (next === undefined) return;
    future.current = future.current.slice(0, -1);
    past.current = [...past.current, nodesNow.current];
    setHistoryLength(past.current.length);
    nodesNow.current = next;
    setNodes(next);
    changed();
  };

  const patchNodes = (ids: ReadonlySet<string>, patch: Partial<CanvasNode>) => {
    commit(
      nodesNow.current.map((n) => (ids.has(n.id) ? { ...n, ...patch } : n)),
    );
  };
  const remove = (ids: ReadonlySet<string>) => {
    if (ids.size === 0) return;
    commit(nodesNow.current.filter((n) => !ids.has(n.id)));
    setSelected(new Set());
    setTyping(null);
  };
  const add = (added: CanvasNode[], type = false) => {
    commit([...nodesNow.current, ...added]);
    setSelected(new Set(added.map((n) => n.id)));
    const first = added[0];
    if (type && first !== undefined) setTyping(first.id);
  };

  // The clipboard: copies of nodes go as marked text; text becomes a card,
  // a picture a media node.
  const clipboard = useRef<string | null>(null);
  const copy = () => {
    const chosen = nodesNow.current.filter((n) => selected.has(n.id));
    if (chosen.length === 0) return;
    const text = copyText(chosen);
    clipboard.current = text;
    void navigator.clipboard.writeText(text).catch(() => undefined);
  };
  const pasteText = (text: string, at: Point) => {
    const copies = copiedNodes(text);
    if (copies !== null) {
      add(pasted(copies, at, snapGrid));
      return;
    }
    if (text.trim() === "") return;
    add([{ ...newCard(at, snapGrid), text }]);
  };
  const addPicture = (attachment: Attachment, at: Point) => {
    const place = (width: number, height: number) => {
      // No wider than 480 at first, keeping its shape.
      const scale = Math.min(1, 480 / Math.max(width, 1));
      add([
        {
          id: newId(),
          kind: "media",
          attachment: attachment.id,
          x: at.x,
          y: at.y,
          width: Math.max(20, Math.round(width * scale)),
          height: Math.max(20, Math.round(height * scale)),
        },
      ]);
    };
    const img = new Image();
    img.onload = () => {
      place(img.naturalWidth, img.naturalHeight);
    };
    img.onerror = () => {
      place(320, 240);
    };
    img.src = attachment.download_url;
  };
  const pastePicture = (file: File, at: Point) => {
    uploadPicture(documentId, file).then(
      (a) => {
        void queryClient.invalidateQueries({
          queryKey: queryKeys.passwordAttachments,
        });
        addPicture(a, at);
      },
      () => {
        setSaveState("failed");
      },
    );
  };
  const paste = async (at: Point) => {
    try {
      const items = await navigator.clipboard.read();
      for (const item of items) {
        const image = item.types.find((t) => t.startsWith("image/"));
        if (image !== undefined) {
          const blob = await item.getType(image);
          pastePicture(new File([blob], "pasted.png", { type: image }), at);
          return;
        }
      }
    } catch {
      // Reading pictures may not be allowed; text may be.
    }
    try {
      pasteText(await navigator.clipboard.readText(), at);
    } catch {
      if (clipboard.current !== null) pasteText(clipboard.current, at);
    }
  };

  /** Where the middle of the screen is on the canvas. */
  const middle = (): Point => {
    const h = helpersNow.current;
    if (h === null) return { x: 0, y: 0 };
    const { width, height } = h.size();
    return toWorld(h.view, width / 2, height / 2);
  };

  // Keys, while editing and not typing in a field.
  useEffect(() => {
    if (!editing) return;
    const typingInField = (t: EventTarget | null) =>
      t instanceof HTMLElement &&
      (t.isContentEditable ||
        ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName));
    const onKey = (e: KeyboardEvent) => {
      if (typingInField(e.target)) return;
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (mod && key === "z") {
        e.preventDefault();
        if (e.shiftKey) redo();
        else undo();
      } else if (mod && key === "y") {
        e.preventDefault();
        redo();
      } else if (mod && key === "c") {
        copy();
      } else if (mod && key === "a") {
        e.preventDefault();
        setSelected(new Set(nodesNow.current.map((n) => n.id)));
      } else if (e.key === "Delete" || e.key === "Backspace") {
        if (selected.size > 0) {
          e.preventDefault();
          remove(selected);
        }
      } else if (e.key === "Escape") {
        setSelected(new Set());
      } else if (e.key === "Enter" && selected.size === 1) {
        const id = [...selected][0];
        const n = nodesNow.current.find((x) => x.id === id);
        if (n !== undefined && n.kind !== "media") {
          e.preventDefault();
          setTyping(n.id);
        }
      }
    };
    const onPaste = (e: ClipboardEvent) => {
      if (typingInField(e.target)) return;
      const data = e.clipboardData;
      if (data === null) return;
      e.preventDefault();
      const file = [...data.files].find((f) => f.type.startsWith("image/"));
      if (file !== undefined) pastePicture(file, middle());
      else pasteText(data.getData("text/plain"), middle());
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("paste", onPaste);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("paste", onPaste);
    };
  });

  // Picking up a node: select it, then move it and what goes with it.
  const onNodeDown = (
    n: CanvasNode,
    e: PointerEvent<HTMLDivElement>,
    h: CanvasHelpers,
  ) => {
    if (!editing || e.button !== 0) return;
    e.stopPropagation();
    if (typing === n.id) return;
    setTyping(null);
    setMenu(null);
    if (e.shiftKey || e.ctrlKey || e.metaKey) {
      const next = new Set(selected);
      if (next.has(n.id)) next.delete(n.id);
      else next.add(n.id);
      setSelected(next);
      return;
    }
    const wasSelected = selected.has(n.id);
    const ids = wasSelected ? selected : new Set([n.id]);
    if (!wasSelected) setSelected(ids);
    const going = moving(nodesNow.current, ids);
    const chosen = nodesNow.current.filter((x) => going.has(x.id));
    e.currentTarget.setPointerCapture(e.pointerId);
    gesture.current = {
      kind: "move",
      pointer: e.pointerId,
      start: h.toCanvas(e),
      origin: new Map(chosen.map((x) => [x.id, { x: x.x, y: x.y }])),
      box: bounds(chosen) ?? rectOf(n),
      others: nodesNow.current
        .filter((x) => !going.has(x.id) && !hidden.has(x.id))
        .map((x) => hitRect(x, folded(x))),
      clicked: n.id,
      wasSelected,
      moved: false,
    };
  };
  const onHandleDown = (
    n: CanvasNode,
    handle: Handle,
    e: PointerEvent,
    h: CanvasHelpers,
  ) => {
    if (e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    gesture.current = {
      kind: "resize",
      pointer: e.pointerId,
      start: h.toCanvas(e),
      id: n.id,
      from: rectOf(n),
      handle,
    };
  };
  const onMove = (e: PointerEvent, h: CanvasHelpers) => {
    const g = gesture.current;
    if (g?.pointer !== e.pointerId) return;
    const at = h.toCanvas(e);
    const dx = at.x - g.start.x;
    const dy = at.y - g.start.y;
    if (g.kind === "resize") {
      setDragging(true);
      const r = resize(g.from, g.handle, dx, dy, snapGrid);
      live(nodesNow.current.map((n) => (n.id === g.id ? { ...n, ...r } : n)));
      return;
    }
    // A small wobble is still a click.
    if (!g.moved && Math.hypot(dx, dy) * h.view.zoom < 3) return;
    if (!g.moved) setDragging(true);
    g.moved = true;
    const d = snapMove(g.box, dx, dy, g.others, {
      grid: snapGrid,
      objects: snapObjects,
      reach: SNAP_DISTANCE / h.view.zoom,
    });
    setGuides(
      snapObjects
        ? alignGuides(
            { ...g.box, x: g.box.x + d.dx, y: g.box.y + d.dy },
            g.others,
          )
        : [],
    );
    live(
      nodesNow.current.map((n) => {
        const o = g.origin.get(n.id);
        return o === undefined ? n : { ...n, x: o.x + d.dx, y: o.y + d.dy };
      }),
    );
  };
  const onUp = (e: PointerEvent) => {
    const g = gesture.current;
    if (g?.pointer !== e.pointerId) return;
    gesture.current = null;
    setDragging(false);
    setGuides([]);
    endGesture();
    // Clicking a node already selected, alone, types into it.
    if (g.kind === "move" && !g.moved && g.wasSelected && selected.size === 1) {
      const n = nodesNow.current.find((x) => x.id === g.clicked);
      if (n !== undefined && n.kind !== "media") setTyping(n.id);
    }
  };

  /** A group is folded: as saved while editing, or as the reader left it. */
  const folded = (n: CanvasNode) =>
    n.kind === "group" &&
    (editing
      ? n.collapsed === true
      : (folds.get(n.id) ?? n.collapsed === true));
  const hidden = hiddenIds(
    nodes.map((n) => (n.kind === "group" ? { ...n, collapsed: folded(n) } : n)),
  );
  const toggle = (n: CanvasNode) => {
    if (editing) {
      patchNodes(new Set([n.id]), { collapsed: !folded(n) });
      // What it held can no longer be seen, so it is no longer selected.
      setSelected(
        (s) =>
          new Set(
            [...s].filter(
              (id) =>
                id === n.id ||
                !inside(nodesNow.current.find((x) => x.id === id) ?? n, n),
            ),
          ),
      );
    } else {
      setFolds((f) => new Map(f).set(n.id, !folded(n)));
    }
  };

  const chosen = nodes.filter((n) => selected.has(n.id));
  const only = chosen.length === 1 ? chosen[0] : undefined;

  /** Lays out the selection, or what the one group selected holds, and fits the group round it. */
  const arrangeSelection = (how: Arrangement) => {
    const all = nodesNow.current;
    const group =
      only?.kind === "group" ? all.find((n) => n.id === only.id) : undefined;
    const targets =
      group !== undefined
        ? directMembers(all, group)
        : all.filter((n) => selected.has(n.id));
    if (targets.length === 0) return;
    const placed = arrange(targets, how);
    // A group laid out carries what it holds, unless it was resized.
    const shift = new Map<string, Point>();
    for (const t of targets) {
      const r = placed.get(t.id);
      if (
        r === undefined ||
        t.kind !== "group" ||
        r.width !== t.width ||
        r.height !== t.height
      )
        continue;
      for (const m of all) {
        if (m.id !== t.id && inside(m, t))
          shift.set(m.id, { x: r.x - t.x, y: r.y - t.y });
      }
    }
    let next = all.map((n) => {
      const r = placed.get(n.id);
      if (r !== undefined) return { ...n, ...r };
      const d = shift.get(n.id);
      return d === undefined ? n : { ...n, x: n.x + d.x, y: n.y + d.y };
    });
    if (group !== undefined) {
      const frame = fitAround(
        next.filter((n) => targets.some((t) => t.id === n.id)),
      );
      if (frame !== null)
        next = next.map((n) => (n.id === group.id ? { ...n, ...frame } : n));
    }
    commit(next);
  };

  const layer = (h: CanvasHelpers) => {
    helpersNow.current = h;
    const { view } = h;
    const box = bounds(chosen.map((n) => hitRect(n, folded(n))));
    // While a box is dragged out, what it would select shows as selected.
    const area =
      h.selection === null ? null : between(h.selection.from, h.selection.to);
    const showing =
      editing && h.selection !== null && area !== null
        ? new Set([
            ...(h.selection.adding ? selected : []),
            ...nodes
              .filter(
                (n) =>
                  !hidden.has(n.id) && intersects(hitRect(n, folded(n)), area),
              )
              .map((n) => n.id),
          ])
        : selected;
    const shown = nodes.filter((n) => showing.has(n.id));
    const around =
      shown.length > 1 ? bounds(shown.map((n) => hitRect(n, folded(n)))) : null;
    const px = (x: number) => x * view.zoom + view.x;
    const py = (y: number) => y * view.zoom + view.y;
    return (
      <>
        <div
          className={classes.layer}
          style={{
            transform: `translate(${String(view.x)}px, ${String(view.y)}px) scale(${String(view.zoom)})`,
          }}
          onPointerMove={(e) => {
            onMove(e, h);
          }}
          onPointerUp={onUp}
          onPointerCancel={onUp}
        >
          {around !== null && (
            <div
              className={classes.selectionBox}
              style={{
                left: around.x - 8,
                top: around.y - 8,
                width: around.width + 16,
                height: around.height + 16,
              }}
            />
          )}
          {drawOrder(nodes.filter((n) => !hidden.has(n.id))).map((n) => (
            <NodeView
              key={n.id}
              node={n}
              editable={editing}
              selected={editing && showing.has(n.id)}
              resizable={editing && only?.id === n.id && h.selection === null}
              editingText={editing && typing === n.id}
              collapsed={folded(n)}
              onToggle={() => {
                toggle(n);
              }}
              onPointerDown={(e) => {
                onNodeDown(n, e, h);
              }}
              onDoubleClick={() => {
                if (editing && n.kind !== "media") {
                  setSelected(new Set([n.id]));
                  setTyping(n.id);
                }
              }}
              onHandleDown={(handle, e) => {
                onHandleDown(n, handle, e, h);
              }}
              onTextDone={(text) => {
                setTyping(null);
                if (text !== (n.text ?? ""))
                  patchNodes(new Set([n.id]), { text });
              }}
            />
          ))}
        </div>
        {guides.length > 0 && (
          <svg className={classes.guides} aria-hidden>
            {guides.map((g) =>
              g.axis === "x" ? (
                <line
                  key={`x${String(g.at)}`}
                  x1={px(g.at)}
                  x2={px(g.at)}
                  y1={py(g.from)}
                  y2={py(g.to)}
                />
              ) : (
                <line
                  key={`y${String(g.at)}`}
                  x1={px(g.from)}
                  x2={px(g.to)}
                  y1={py(g.at)}
                  y2={py(g.at)}
                />
              ),
            )}
            {guides.flatMap((g) =>
              g.points.map((p) => (
                <circle
                  key={`${g.axis}${String(p.x)},${String(p.y)}`}
                  cx={px(p.x)}
                  cy={py(p.y)}
                  r={3}
                />
              )),
            )}
          </svg>
        )}
        {editing &&
          box !== null &&
          typing === null &&
          !dragging &&
          h.selection === null && (
            <NodeToolbar
              nodes={chosen}
              left={(box.x + box.width / 2) * view.zoom + view.x}
              top={
                box.y * view.zoom +
                view.y -
                (chosen.some((n) => n.kind === "group" && !folded(n)) ? 48 : 14)
              }
              onDelete={() => {
                remove(selected);
              }}
              onZoom={() => {
                h.zoomTo(box);
              }}
              onArrange={
                chosen.length > 1 || (only?.kind === "group" && !folded(only))
                  ? arrangeSelection
                  : undefined
              }
              onEdit={
                only !== undefined && only.kind !== "media"
                  ? () => {
                      setTyping(only.id);
                    }
                  : undefined
              }
              onPatch={(patch: NodePatch) => {
                patchNodes(selected, patch);
              }}
            />
          )}
        {editing && menu !== null && (
          <Menu
            opened
            onChange={(o) => {
              if (!o) setMenu(null);
            }}
            position="bottom-start"
            offset={2}
            width="14rem"
            withinPortal
          >
            <Menu.Target>
              <div
                className={classes.anchor}
                style={{ left: menu.screen.x, top: menu.screen.y }}
              />
            </Menu.Target>
            <Menu.Dropdown aria-label="Canvas">
              <Menu.Item
                leftSection={<IconFile aria-hidden size="1rem" />}
                onClick={() => {
                  add([newCard(menu.at, snapGrid)], true);
                }}
              >
                Add Card
              </Menu.Item>
              <Menu.Item
                leftSection={<IconPhoto aria-hidden size="1rem" />}
                onClick={() => {
                  setMedia(menu.at);
                }}
              >
                Add Media
              </Menu.Item>
              <Menu.Item
                leftSection={<IconBoxMultiple aria-hidden size="1rem" />}
                onClick={() => {
                  const group = newGroup(chosen, menu.at, snapGrid);
                  // Under what it holds: groups are drawn first anyway.
                  commit([group, ...nodesNow.current]);
                  setSelected(new Set([group.id]));
                }}
              >
                Create Group
              </Menu.Item>
              <Menu.Divider />
              <Menu.Item
                leftSection={<IconArrowBackUp aria-hidden size="1rem" />}
                disabled={historyLength === 0}
                onClick={undo}
              >
                Undo
              </Menu.Item>
              <Menu.Divider />
              <Menu.Item
                leftSection={<IconClipboard aria-hidden size="1rem" />}
                onClick={() => {
                  void paste(menu.at);
                }}
              >
                Paste
              </Menu.Item>
              <Menu.Divider />
              <Menu.Item
                aria-checked={snapGrid}
                leftSection={<IconGridDots aria-hidden size="1rem" />}
                rightSection={
                  snapGrid ? <IconCheck aria-hidden size="1rem" /> : null
                }
                closeMenuOnClick={false}
                onClick={() => {
                  setSnapGrid(!snapGrid);
                }}
              >
                Snap to Grid
              </Menu.Item>
              <Menu.Item
                aria-checked={snapObjects}
                leftSection={<IconLayoutAlignMiddle aria-hidden size="1rem" />}
                rightSection={
                  snapObjects ? <IconCheck aria-hidden size="1rem" /> : null
                }
                closeMenuOnClick={false}
                onClick={() => {
                  setSnapObjects(!snapObjects);
                }}
              >
                Snap to Objects
              </Menu.Item>
            </Menu.Dropdown>
          </Menu>
        )}
      </>
    );
  };

  return (
    <>
      <Canvas
        id={documentId}
        label={label}
        layer={layer}
        onSelect={
          editing
            ? (from, to, adding) => {
                setTyping(null);
                setMenu(null);
                const box = between(from, to);
                const zoom = helpersNow.current?.view.zoom ?? 1;
                // A click on the grid lets go of everything.
                if (box.width * zoom < 3 && box.height * zoom < 3) {
                  if (!adding) setSelected(new Set());
                  return;
                }
                const hit = nodesNow.current
                  .filter(
                    (n) =>
                      !hidden.has(n.id) &&
                      intersects(hitRect(n, folded(n)), box),
                  )
                  .map((n) => n.id);
                setSelected(new Set([...(adding ? selected : []), ...hit]));
              }
            : undefined
        }
        onMenu={
          editing
            ? (at, screen) => {
                setTyping(null);
                setMenu({ at, screen });
              }
            : undefined
        }
      >
        {children}
        {editing && saveState !== "saved" && (
          <Group gap={6} className={classes.status} aria-live="polite">
            {saveState === "saving" ? (
              <>
                <Loader size="xs" aria-hidden />
                <Text size="xs" c="dimmed">
                  Saving…
                </Text>
              </>
            ) : (
              <>
                <IconAlertCircle
                  aria-hidden
                  size="1rem"
                  color="var(--mantine-color-red-6)"
                />
                <Text size="xs" c="red">
                  Not saved.{" "}
                  <Text
                    span
                    size="xs"
                    td="underline"
                    style={{ cursor: "pointer" }}
                    onClick={() => {
                      dirty.current = true;
                      save();
                    }}
                  >
                    Try again
                  </Text>
                </Text>
              </>
            )}
          </Group>
        )}
      </Canvas>
      <AddMediaModal
        documentId={documentId}
        opened={media !== null}
        onClose={() => {
          setMedia(null);
        }}
        onChoose={(a) => {
          const at = media ?? middle();
          setMedia(null);
          addPicture(a, at);
        }}
      />
    </>
  );
}
