// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Where a canvas is looked at from: a point on screen is the canvas point
// times `zoom`, plus `x` and `y`.

export interface Viewport {
  x: number;
  y: number;
  zoom: number;
}

export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 4;
/** The grid's spacing at 100%, in canvas units. */
export const GRID = 20;

export const HOME: Viewport = { x: 0, y: 0, zoom: 1 };

const clamp = (n: number, lo: number, hi: number) =>
  Math.min(hi, Math.max(lo, n));

/**
 * A view as saved: kept only if it is one, within the zoom limits; otherwise
 * the starting view.
 */
export function parseView(saved: string | null): Viewport {
  if (saved === null) return HOME;
  try {
    const v: unknown = JSON.parse(saved);
    if (typeof v !== "object" || v === null) return HOME;
    const { x, y, zoom } = v as Record<string, unknown>;
    if (
      typeof x !== "number" ||
      typeof y !== "number" ||
      typeof zoom !== "number"
    )
      return HOME;
    if (![x, y, zoom].every(Number.isFinite)) return HOME;
    return { x, y, zoom: clamp(zoom, MIN_ZOOM, MAX_ZOOM) };
  } catch {
    return HOME;
  }
}

/** Moved by a distance on screen. */
export function pan(v: Viewport, dx: number, dy: number): Viewport {
  return { ...v, x: v.x + dx, y: v.y + dy };
}

/** Zoomed by `factor`, keeping the canvas point under screen point (`px`, `py`) in place. */
export function zoomAt(
  v: Viewport,
  factor: number,
  px: number,
  py: number,
): Viewport {
  const zoom = clamp(v.zoom * factor, MIN_ZOOM, MAX_ZOOM);
  const k = zoom / v.zoom;
  return { zoom, x: px - (px - v.x) * k, y: py - (py - v.y) * k };
}

/** A wheel event's distances in pixels, whatever unit the browser gave them in. */
export function wheelPixels(
  e: Pick<WheelEvent, "deltaX" | "deltaY" | "deltaMode">,
): {
  dx: number;
  dy: number;
} {
  const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? 800 : 1;
  return { dx: e.deltaX * unit, dy: e.deltaY * unit };
}

/**
 * What a wheel event does: with Ctrl (or a trackpad pinch, which browsers send
 * as Ctrl), zoom around the pointer; with Shift, move sideways; otherwise
 * move up and down (and sideways, for a trackpad's sideways swipe).
 */
export function wheel(
  v: Viewport,
  e: Pick<
    WheelEvent,
    "deltaX" | "deltaY" | "deltaMode" | "ctrlKey" | "shiftKey"
  >,
  px: number,
  py: number,
): Viewport {
  const { dx, dy } = wheelPixels(e);
  if (e.ctrlKey) return zoomAt(v, Math.exp(-dy * 0.002), px, py);
  // Some browsers already turn Shift+wheel into a sideways delta.
  if (e.shiftKey) return pan(v, -(dx !== 0 ? dx : dy), 0);
  return pan(v, -dx, -dy);
}

/**
 * The grid's spacing on screen: doubled as the canvas zooms out, so dots
 * never crowd closer than `min` pixels.
 */
export function gridSpacing(zoom: number, min = 12): number {
  let spacing = GRID * zoom;
  while (spacing < min) spacing *= 2;
  return spacing;
}

/** A point on the canvas, in its own units. */
export interface Point {
  x: number;
  y: number;
}

/** Where on the canvas a point of the screen, relative to it, falls. */
export function toWorld(v: Viewport, px: number, py: number): Point {
  return { x: (px - v.x) / v.zoom, y: (py - v.y) / v.zoom };
}

/**
 * The box on the screen between two corners on the canvas, whichever way it
 * was dragged.
 */
export function screenBox(
  v: Viewport,
  a: Point,
  b: Point,
): { left: number; top: number; width: number; height: number } {
  const left = Math.min(a.x, b.x) * v.zoom + v.x;
  const top = Math.min(a.y, b.y) * v.zoom + v.y;
  return {
    left,
    top,
    width: Math.abs(a.x - b.x) * v.zoom,
    height: Math.abs(a.y - b.y) * v.zoom,
  };
}

/** How near an edge, in pixels, a selection starts moving the canvas. */
export const EDGE = 40;
/** The fastest it moves, in pixels a frame, at or past the edge. */
export const EDGE_SPEED = 14;

/**
 * How far to move the canvas this frame while a selection is dragged at
 * (px, py) in a w by h surface: toward the edge it is near, faster the
 * nearer, so what lies past that edge comes into view.
 */
export function edgePan(
  px: number,
  py: number,
  w: number,
  h: number,
): { dx: number; dy: number } {
  const along = (p: number, size: number) => {
    if (p < EDGE) return (EDGE_SPEED * Math.min(EDGE, EDGE - p)) / EDGE;
    if (p > size - EDGE)
      return (-EDGE_SPEED * Math.min(EDGE, p - (size - EDGE))) / EDGE;
    return 0;
  };
  return { dx: along(px, w), dy: along(py, h) };
}

/**
 * The view that shows `box` whole in the middle of a surface `w` by `h`
 * pixels, with `pad` pixels around it, zoomed in no further than 100%.
 */
export function fitView(
  box: { x: number; y: number; width: number; height: number },
  w: number,
  h: number,
  pad = 80,
): Viewport {
  const fit = Math.min(
    (w - 2 * pad) / Math.max(box.width, 1),
    (h - 2 * pad) / Math.max(box.height, 1),
  );
  const zoom = Math.min(1, Math.max(MIN_ZOOM, fit));
  return {
    zoom,
    x: w / 2 - (box.x + box.width / 2) * zoom,
    y: h / 2 - (box.y + box.height / 2) * zoom,
  };
}
