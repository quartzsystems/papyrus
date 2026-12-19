// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// What a canvas holds, and the arithmetic of editing it: placing, snapping,
// resizing, grouping and copying. No React here.

import type { Schemas } from "../api/client";
import { GRID, type Point } from "./viewport";

export type CanvasNode = Schemas["CanvasNode"];
export type NodeShape = Schemas["CanvasShape"];
export type NodeAlign = Schemas["CanvasAlign"];
export type NodeOutline = Schemas["CanvasOutline"];

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A new card's size, in canvas units. */
export const CARD_SIZE = { width: 260, height: 60 } as const;
/** The smallest side a node is resized to. */
export const MIN_SIDE = 20;

/** The named colours, in the order the palette shows them. */
export const COLORS = [
  "red",
  "orange",
  "yellow",
  "green",
  "cyan",
  "purple",
] as const;

/** A card's shape when it has none set. */
export const DEFAULT_SHAPE: NodeShape = "rounded";

/** The shapes, in the order the toolbar shows them. */
export const SHAPES: readonly { shape: NodeShape; label: string }[] = [
  { shape: "rectangle", label: "Rectangle" },
  { shape: "rounded", label: "Rounded rectangle" },
  { shape: "diamond", label: "Decision" },
  { shape: "parallelogram", label: "Input / output" },
  { shape: "ellipse", label: "Ellipse" },
  { shape: "process", label: "Predefined process" },
  { shape: "document", label: "Document" },
  { shape: "cylinder", label: "Database" },
];

let counter = 0;
/** An id no other node of this canvas has. */
export function newId(): string {
  counter += 1;
  return `${Date.now().toString(36)}${counter.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

export const snap = (v: number, step = GRID) => Math.round(v / step) * step;

export const rectOf = (n: Rect): Rect => ({
  x: n.x,
  y: n.y,
  width: n.width,
  height: n.height,
});

/** The box around every rectangle given. */
export function bounds(rects: readonly Rect[]): Rect | null {
  if (rects.length === 0) return null;
  const left = Math.min(...rects.map((r) => r.x));
  const top = Math.min(...rects.map((r) => r.y));
  const right = Math.max(...rects.map((r) => r.x + r.width));
  const bottom = Math.max(...rects.map((r) => r.y + r.height));
  return { x: left, y: top, width: right - left, height: bottom - top };
}

export const intersects = (a: Rect, b: Rect) =>
  a.x < b.x + b.width &&
  b.x < a.x + a.width &&
  a.y < b.y + b.height &&
  b.y < a.y + a.height;

export const inside = (inner: Rect, outer: Rect) =>
  inner.x >= outer.x &&
  inner.y >= outer.y &&
  inner.x + inner.width <= outer.x + outer.width &&
  inner.y + inner.height <= outer.y + outer.height;

/** The box between two corners, whichever way it was dragged. */
export const between = (a: Point, b: Point): Rect => ({
  x: Math.min(a.x, b.x),
  y: Math.min(a.y, b.y),
  width: Math.abs(a.x - b.x),
  height: Math.abs(a.y - b.y),
});

/**
 * What moves when `ids` are dragged: those nodes, and everything lying wholly
 * inside a group among them.
 */
export function moving(
  nodes: readonly CanvasNode[],
  ids: ReadonlySet<string>,
): Set<string> {
  const out = new Set(ids);
  for (const g of nodes) {
    if (g.kind !== "group" || !ids.has(g.id)) continue;
    for (const n of nodes) if (n.id !== g.id && inside(n, g)) out.add(n.id);
  }
  return out;
}

/** How near, in screen pixels, an edge snaps to another's. */
export const SNAP_DISTANCE = 8;

/**
 * Where a box being moved by (dx, dy) lands: on the grid, and then lined up
 * with the edges or middle of another box if one is within `reach` canvas
 * units. Returns the offset to use.
 */
export function snapMove(
  box: Rect,
  dx: number,
  dy: number,
  others: readonly Rect[],
  options: { grid: boolean; objects: boolean; reach: number },
): { dx: number; dy: number } {
  let x = box.x + dx;
  let y = box.y + dy;
  if (options.grid) {
    x = snap(x);
    y = snap(y);
  }
  if (options.objects) {
    const align = (start: number, size: number, lines: number[]) => {
      let best: number | null = null;
      for (const edge of [start, start + size / 2, start + size]) {
        for (const line of lines) {
          const d = line - edge;
          if (
            Math.abs(d) <= options.reach &&
            (best === null || Math.abs(d) < Math.abs(best))
          ) {
            best = d;
          }
        }
      }
      return best ?? 0;
    };
    const xs = others.flatMap((o) => [o.x, o.x + o.width / 2, o.x + o.width]);
    const ys = others.flatMap((o) => [o.y, o.y + o.height / 2, o.y + o.height]);
    // Lined up with a neighbour wins over the grid.
    const ax = align(box.x + dx, box.width, xs);
    const ay = align(box.y + dy, box.height, ys);
    if (ax !== 0) x = box.x + dx + ax;
    if (ay !== 0) y = box.y + dy + ay;
  }
  return { dx: x - box.x, dy: y - box.y };
}

/** Which side or corner a resize handle drags. */
export type Handle = "n" | "s" | "e" | "w" | "ne" | "nw" | "se" | "sw";
export const HANDLES: readonly Handle[] = [
  "nw",
  "n",
  "ne",
  "e",
  "se",
  "s",
  "sw",
  "w",
];

/** The box after dragging `handle` by (dx, dy), no smaller than MIN_SIDE. */
export function resize(
  start: Rect,
  handle: Handle,
  dx: number,
  dy: number,
  grid: boolean,
): Rect {
  let left = start.x;
  let top = start.y;
  let right = start.x + start.width;
  let bottom = start.y + start.height;
  const g = (v: number) => (grid ? snap(v) : v);
  if (handle.includes("w")) left = Math.min(g(left + dx), right - MIN_SIDE);
  if (handle.includes("e")) right = Math.max(g(right + dx), left + MIN_SIDE);
  if (handle.includes("n")) top = Math.min(g(top + dy), bottom - MIN_SIDE);
  if (handle.includes("s")) bottom = Math.max(g(bottom + dy), top + MIN_SIDE);
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/** A new card at `at`, its top left corner there. */
export function newCard(at: Point, grid: boolean): CanvasNode {
  return {
    id: newId(),
    kind: "card",
    x: grid ? snap(at.x) : at.x,
    y: grid ? snap(at.y) : at.y,
    ...CARD_SIZE,
  };
}

/** Room around what a new group holds, and above it for nothing but air. */
const GROUP_PAD = 40;

/** A group around `rects`, or an empty one at `at` when there are none. */
export function newGroup(
  rects: readonly Rect[],
  at: Point,
  grid: boolean,
): CanvasNode {
  const box = bounds(rects);
  const g = (v: number) => (grid ? snap(v) : v);
  const frame = box
    ? {
        x: g(box.x - GROUP_PAD),
        y: g(box.y - GROUP_PAD),
        width: g(box.width + 2 * GROUP_PAD),
        height: g(box.height + 2 * GROUP_PAD),
      }
    : { x: g(at.x), y: g(at.y), width: 400, height: 280 };
  return { id: newId(), kind: "group", ...frame };
}

/** Groups are drawn first, under everything else, in their own order. */
export function drawOrder(nodes: readonly CanvasNode[]): CanvasNode[] {
  return [
    ...nodes.filter((n) => n.kind === "group"),
    ...nodes.filter((n) => n.kind !== "group"),
  ];
}

// Copy and paste: what the clipboard holds is marked, so plain text is not
// taken for nodes.
const MARK = "papyrus-canvas";

export function copyText(nodes: readonly CanvasNode[]): string {
  return JSON.stringify({ [MARK]: nodes });
}

/** Nodes copied from a canvas, if that is what `text` is. */
export function copiedNodes(text: string): CanvasNode[] | null {
  try {
    const v: unknown = JSON.parse(text);
    if (typeof v !== "object" || v === null || !(MARK in v)) return null;
    const nodes = (v as Record<string, unknown>)[MARK];
    return Array.isArray(nodes) ? (nodes as CanvasNode[]) : null;
  } catch {
    return null;
  }
}

/** Copies placed with their top left at `at`, each with a new id. */
export function pasted(
  nodes: readonly CanvasNode[],
  at: Point,
  grid: boolean,
): CanvasNode[] {
  const box = bounds(nodes);
  if (box === null) return [];
  const dx = (grid ? snap(at.x) : at.x) - box.x;
  const dy = (grid ? snap(at.y) : at.y) - box.y;
  return nodes.map((n) => ({ ...n, id: newId(), x: n.x + dx, y: n.y + dy }));
}

/** The outline of a shape `w` by `h`, as SVG path data. */
export function shapePath(shape: NodeShape, w: number, h: number): string {
  switch (shape) {
    case "rectangle":
    case "process":
      return `M0 0H${String(w)}V${String(h)}H0Z`;
    case "rounded": {
      const r = Math.min(12, w / 4, h / 4);
      return [
        `M${String(r)} 0H${String(w - r)}`,
        `Q${String(w)} 0 ${String(w)} ${String(r)}V${String(h - r)}`,
        `Q${String(w)} ${String(h)} ${String(w - r)} ${String(h)}H${String(r)}`,
        `Q0 ${String(h)} 0 ${String(h - r)}V${String(r)}Q0 0 ${String(r)} 0Z`,
      ].join("");
    }
    case "diamond":
      return `M${String(w / 2)} 0L${String(w)} ${String(h / 2)}L${String(w / 2)} ${String(h)}L0 ${String(h / 2)}Z`;
    case "parallelogram": {
      const k = Math.min(w * 0.2, h * 0.6);
      return `M${String(k)} 0H${String(w)}L${String(w - k)} ${String(h)}H0Z`;
    }
    case "ellipse":
      return `M0 ${String(h / 2)}A${String(w / 2)} ${String(h / 2)} 0 1 0 ${String(w)} ${String(h / 2)}A${String(w / 2)} ${String(h / 2)} 0 1 0 0 ${String(h / 2)}Z`;
    case "document": {
      const a = Math.min(h * 0.12, 14);
      return `M0 0H${String(w)}V${String(h - a)}Q${String((3 * w) / 4)} ${String(h - 3 * a)} ${String(w / 2)} ${String(h - a)}T0 ${String(h - a)}Z`;
    }
    case "cylinder": {
      const ry = Math.min(h * 0.15, 16);
      return `M0 ${String(ry)}A${String(w / 2)} ${String(ry)} 0 0 1 ${String(w)} ${String(ry)}V${String(h - ry)}A${String(w / 2)} ${String(ry)} 0 0 1 0 ${String(h - ry)}Z`;
    }
  }
}

/** Lines drawn inside a shape besides its outline: the process's bars, the cylinder's rim. */
export function shapeDetail(
  shape: NodeShape,
  w: number,
  h: number,
): string | null {
  if (shape === "process") {
    const b = Math.min(14, w * 0.1);
    return `M${String(b)} 0V${String(h)}M${String(w - b)} 0V${String(h)}`;
  }
  if (shape === "cylinder") {
    const ry = Math.min(h * 0.15, 16);
    return `M0 ${String(ry)}A${String(w / 2)} ${String(ry)} 0 0 0 ${String(w)} ${String(ry)}`;
  }
  return null;
}

/** How far in from each side a shape's text sits, as fractions of the side. */
export function textInset(shape: NodeShape): { x: number; y: number } {
  switch (shape) {
    case "diamond":
      return { x: 0.22, y: 0.2 };
    case "ellipse":
      return { x: 0.14, y: 0.12 };
    case "parallelogram":
      return { x: 0.14, y: 0 };
    case "process":
      return { x: 0.08, y: 0 };
    default:
      return { x: 0, y: 0 };
  }
}

/** The theme colour and shade each named colour is drawn in. */
const PALETTE: Record<(typeof COLORS)[number], string> = {
  red: "red-6",
  orange: "orange-5",
  yellow: "yellow-3",
  green: "green-6",
  cyan: "cyan-4",
  purple: "violet-4",
};

const named = (c: string): c is (typeof COLORS)[number] =>
  (COLORS as readonly string[]).includes(c);

/** The colour a node is drawn in, as CSS. */
export function colorOf(color: string | undefined): string {
  if (color === undefined) return "var(--mantine-color-dark-2)";
  if (named(color)) return `var(--mantine-color-${PALETTE[color]})`;
  return color;
}

/**
 * A line that two boxes share while one is moved: a side or the middle of
 * each, lined up. `axis` "x" is upright, at `at` across and from `from` to
 * `to` down; "y" lies flat. `points` mark where it meets each box.
 */
export interface Guide {
  axis: "x" | "y";
  at: number;
  from: number;
  to: number;
  points: Point[];
}

/** The lines `box` shares with any of `others`, merged where they coincide. */
export function alignGuides(box: Rect, others: readonly Rect[]): Guide[] {
  const out: Guide[] = [];
  const lines = (r: Rect, axis: "x" | "y") =>
    axis === "x"
      ? [
          { at: r.x, edge: true },
          { at: r.x + r.width / 2, edge: false },
          { at: r.x + r.width, edge: true },
        ]
      : [
          { at: r.y, edge: true },
          { at: r.y + r.height / 2, edge: false },
          { at: r.y + r.height, edge: true },
        ];
  // Where a line meets a box: both ends of a side, the middle of a middle.
  const marks = (
    r: Rect,
    axis: "x" | "y",
    at: number,
    edge: boolean,
  ): Point[] => {
    const start = axis === "x" ? r.y : r.x;
    const size = axis === "x" ? r.height : r.width;
    const along = edge ? [start, start + size] : [start + size / 2];
    return along.map((a) => (axis === "x" ? { x: at, y: a } : { x: a, y: at }));
  };
  for (const axis of ["x", "y"] as const) {
    for (const o of others) {
      for (const a of lines(box, axis)) {
        for (const b of lines(o, axis)) {
          if (Math.abs(a.at - b.at) > 0.5) continue;
          const points = [
            ...marks(box, axis, a.at, a.edge),
            ...marks(o, axis, a.at, b.edge),
          ];
          const along = points.map((p) => (axis === "x" ? p.y : p.x));
          const from = Math.min(...along);
          const to = Math.max(...along);
          const same = out.find(
            (g) => g.axis === axis && Math.abs(g.at - a.at) <= 0.5,
          );
          if (same === undefined)
            out.push({ axis, at: a.at, from, to, points });
          else {
            same.from = Math.min(same.from, from);
            same.to = Math.max(same.to, to);
            same.points.push(...points);
          }
        }
      }
    }
  }
  return out;
}

/** The nodes inside groups folded down to their title: not drawn. */
export function hiddenIds(nodes: readonly CanvasNode[]): Set<string> {
  const out = new Set<string>();
  for (const g of nodes) {
    if (g.kind !== "group" || g.collapsed !== true) continue;
    for (const n of nodes) if (n.id !== g.id && inside(n, g)) out.add(n.id);
  }
  return out;
}

/**
 * What a group holds directly: the nodes wholly inside it that are not
 * inside another group it holds.
 */
export function directMembers(
  nodes: readonly CanvasNode[],
  group: CanvasNode,
): CanvasNode[] {
  const all = nodes.filter((n) => n.id !== group.id && inside(n, group));
  return all.filter(
    (n) =>
      !all.some((g) => g.kind === "group" && g.id !== n.id && inside(n, g)),
  );
}

/** The ways a selection, or what a group holds, can be laid out. */
export type Arrangement =
  | "left"
  | "center"
  | "right"
  | "top"
  | "middle"
  | "bottom"
  | "row"
  | "column"
  | "grid"
  | "spread-x"
  | "spread-y"
  | "justify-x"
  | "justify-y";

/** The space left between nodes put in a row, a column or a grid. */
export const GAP = GRID;

/** Where each of `rects` goes when laid out `how`, by id; unmoved ones too. */
export function arrange(
  rects: readonly (Rect & { id: string })[],
  how: Arrangement,
): Map<string, Rect> {
  const out = new Map<string, Rect>();
  const box = bounds(rects);
  if (box === null) return out;
  const put = (r: Rect & { id: string }, p: Partial<Rect>) => {
    out.set(r.id, { ...rectOf(r), ...p });
  };
  const byX = [...rects].sort((a, b) => a.x - b.x || a.y - b.y);
  const byY = [...rects].sort((a, b) => a.y - b.y || a.x - b.x);
  const widest = Math.max(...rects.map((r) => r.width));
  const tallest = Math.max(...rects.map((r) => r.height));
  switch (how) {
    case "left":
      for (const r of rects) put(r, { x: box.x });
      break;
    case "center":
      for (const r of rects) put(r, { x: box.x + box.width / 2 - r.width / 2 });
      break;
    case "right":
      for (const r of rects) put(r, { x: box.x + box.width - r.width });
      break;
    case "top":
      for (const r of rects) put(r, { y: box.y });
      break;
    case "middle":
      for (const r of rects)
        put(r, { y: box.y + box.height / 2 - r.height / 2 });
      break;
    case "bottom":
      for (const r of rects) put(r, { y: box.y + box.height - r.height });
      break;
    case "row": {
      let x = box.x;
      for (const r of byX) {
        put(r, { x, y: box.y });
        x += r.width + GAP;
      }
      break;
    }
    case "column": {
      let y = box.y;
      for (const r of byY) {
        put(r, { x: box.x, y });
        y += r.height + GAP;
      }
      break;
    }
    case "grid": {
      const cols = Math.ceil(Math.sqrt(rects.length));
      byY.forEach((r, i) => {
        put(r, {
          x: box.x + (i % cols) * (widest + GAP),
          y: box.y + Math.floor(i / cols) * (tallest + GAP),
        });
      });
      break;
    }
    case "spread-x": {
      const gap =
        (box.width - rects.reduce((s, r) => s + r.width, 0)) /
        Math.max(1, rects.length - 1);
      let x = box.x;
      for (const r of byX) {
        put(r, { x });
        x += r.width + gap;
      }
      break;
    }
    case "spread-y": {
      const gap =
        (box.height - rects.reduce((s, r) => s + r.height, 0)) /
        Math.max(1, rects.length - 1);
      let y = box.y;
      for (const r of byY) {
        put(r, { y });
        y += r.height + gap;
      }
      break;
    }
    case "justify-x":
      for (const r of rects) put(r, { width: widest });
      break;
    case "justify-y":
      for (const r of rects) put(r, { height: tallest });
      break;
  }
  return out;
}

/** A group's frame fitted around what it holds. */
export function fitAround(rects: readonly Rect[]): Rect | null {
  const box = bounds(rects);
  return (
    box && {
      x: box.x - GROUP_PAD,
      y: box.y - GROUP_PAD,
      width: box.width + 2 * GROUP_PAD,
      height: box.height + 2 * GROUP_PAD,
    }
  );
}
