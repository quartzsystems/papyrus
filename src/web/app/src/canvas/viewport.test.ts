// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { describe, expect, it } from "vitest";
import {
  gridSpacing,
  EDGE,
  EDGE_SPEED,
  edgePan,
  HOME,
  MAX_ZOOM,
  MIN_ZOOM,
  parseView,
  screenBox,
  toWorld,
  wheel,
  zoomAt,
} from "./viewport";

const e = (deltaY: number, extra: Partial<WheelEvent> = {}) => ({
  deltaX: 0,
  deltaY,
  deltaMode: 0,
  ctrlKey: false,
  shiftKey: false,
  ...extra,
});

describe("canvas viewport", () => {
  it("scrolls up and down, sideways with Shift", () => {
    expect(wheel(HOME, e(100), 0, 0)).toEqual({ x: 0, y: -100, zoom: 1 });
    expect(wheel(HOME, e(100, { shiftKey: true }), 0, 0)).toEqual({
      x: -100,
      y: 0,
      zoom: 1,
    });
    // A browser that already made it sideways.
    expect(wheel(HOME, e(0, { shiftKey: true, deltaX: 40 }), 0, 0)).toEqual({
      x: -40,
      y: 0,
      zoom: 1,
    });
    // Lines are 16 pixels.
    expect(wheel(HOME, e(3, { deltaMode: 1 }), 0, 0).y).toBe(-48);
  });

  it("zooms with Ctrl around the pointer, within its limits", () => {
    const zoomedIn = wheel(HOME, e(-100, { ctrlKey: true }), 200, 100);
    expect(zoomedIn.zoom).toBeGreaterThan(1);
    // The canvas point under the pointer stays under it.
    const under = (v: typeof HOME) => [
      (200 - v.x) / v.zoom,
      (100 - v.y) / v.zoom,
    ];
    expect(under(zoomedIn)[0]).toBeCloseTo(200);
    expect(under(zoomedIn)[1]).toBeCloseTo(100);
    expect(wheel(HOME, e(100, { ctrlKey: true }), 0, 0).zoom).toBeLessThan(1);
    expect(zoomAt(HOME, 1000, 0, 0).zoom).toBe(MAX_ZOOM);
    expect(zoomAt(HOME, 0.0001, 0, 0).zoom).toBe(MIN_ZOOM);
  });

  it("spreads the grid out as it zooms out", () => {
    expect(gridSpacing(1)).toBe(20);
    expect(gridSpacing(2)).toBe(40);
    expect(gridSpacing(0.5)).toBe(20);
    expect(gridSpacing(0.1)).toBe(16);
  });

  it("reads a saved view, or starts over from a bad one", () => {
    expect(parseView(JSON.stringify({ x: 5, y: -3, zoom: 2 }))).toEqual({
      x: 5,
      y: -3,
      zoom: 2,
    });
    expect(parseView(JSON.stringify({ x: 0, y: 0, zoom: 50 })).zoom).toBe(
      MAX_ZOOM,
    );
    expect(parseView(null)).toEqual(HOME);
    expect(parseView("not json")).toEqual(HOME);
    expect(parseView(JSON.stringify({ x: "1", y: 0, zoom: 1 }))).toEqual(HOME);
  });

  it("draws a selection between two canvas points, dragged either way", () => {
    const v = { x: 10, y: 20, zoom: 2 };
    const a = toWorld(v, 50, 60);
    expect(a).toEqual({ x: 20, y: 20 });
    const b = toWorld(v, 30, 100);
    expect(screenBox(v, a, b)).toEqual({
      left: 30,
      top: 60,
      width: 20,
      height: 40,
    });
    // The same box from the other corner, and it follows the view.
    expect(screenBox(v, b, a)).toEqual(screenBox(v, a, b));
    expect(screenBox({ ...v, x: 0 }, a, b).left).toBe(20);
  });

  it("moves the canvas toward the edge a selection is dragged to", () => {
    expect(edgePan(200, 150, 400, 300)).toEqual({ dx: 0, dy: 0 });
    // Near the right edge the canvas moves left, to show what is right of it.
    expect(edgePan(400 - EDGE / 2, 150, 400, 300).dx).toBe(-EDGE_SPEED / 2);
    // Past the top edge: the full speed, and no faster.
    expect(edgePan(200, -500, 400, 300)).toEqual({ dx: 0, dy: EDGE_SPEED });
    expect(edgePan(0, 300, 400, 300)).toEqual({
      dx: EDGE_SPEED,
      dy: -EDGE_SPEED,
    });
  });
});
