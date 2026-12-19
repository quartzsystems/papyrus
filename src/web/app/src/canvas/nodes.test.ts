// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { describe, expect, it } from "vitest";
import {
  alignGuides,
  arrange,
  colorOf,
  copiedNodes,
  directMembers,
  hiddenIds,
  copyText,
  drawOrder,
  HANDLES,
  moving,
  newGroup,
  pasted,
  resize,
  SHAPES,
  shapePath,
  snapMove,
  type CanvasNode,
} from "./nodes";

const card = (
  id: string,
  x: number,
  y: number,
  width = 100,
  height = 40,
): CanvasNode => ({
  id,
  kind: "card",
  x,
  y,
  width,
  height,
});

describe("canvas nodes", () => {
  it("resize from every side and corner, never below the smallest side", () => {
    const r = { x: 100, y: 100, width: 200, height: 100 };
    expect(resize(r, "e", 40, 999, false)).toEqual({
      x: 100,
      y: 100,
      width: 240,
      height: 100,
    });
    expect(resize(r, "w", -40, 0, false)).toEqual({
      x: 60,
      y: 100,
      width: 240,
      height: 100,
    });
    expect(resize(r, "n", 0, 30, false)).toEqual({
      x: 100,
      y: 130,
      width: 200,
      height: 70,
    });
    expect(resize(r, "s", 0, 30, false)).toEqual({
      x: 100,
      y: 100,
      width: 200,
      height: 130,
    });
    expect(resize(r, "se", 13, 7, true)).toEqual({
      x: 100,
      y: 100,
      width: 220,
      height: 100,
    });
    expect(resize(r, "nw", 500, 500, false)).toEqual({
      x: 280,
      y: 180,
      width: 20,
      height: 20,
    });
    expect(HANDLES).toHaveLength(8);
  });

  it("snap a move to the grid, or to a neighbour's edges and middle", () => {
    const box = { x: 0, y: 0, width: 100, height: 40 };
    const off = { grid: false, objects: false, reach: 8 };
    expect(snapMove(box, 13, 27, [], off)).toEqual({ dx: 13, dy: 27 });
    expect(snapMove(box, 13, 27, [], { ...off, grid: true })).toEqual({
      dx: 20,
      dy: 20,
    });
    // Its left edge 3 short of the other's left edge, its top 5 past the other's middle.
    const other = { x: 300, y: 200, width: 100, height: 100 };
    expect(snapMove(box, 297, 255, [other], { ...off, objects: true })).toEqual(
      {
        dx: 300,
        dy: 250,
      },
    );
    // Too far to line up: the move stands.
    expect(snapMove(box, 280, 100, [other], { ...off, objects: true })).toEqual(
      {
        dx: 280,
        dy: 100,
      },
    );
  });

  it("move a group with what lies inside it", () => {
    const group: CanvasNode = {
      id: "g",
      kind: "group",
      x: 0,
      y: 0,
      width: 400,
      height: 300,
    };
    const nodes = [
      group,
      card("in", 20, 20),
      card("out", 500, 20),
      card("half", 350, 20),
    ];
    expect([...moving(nodes, new Set(["g"]))].sort()).toEqual(["g", "in"]);
    expect([...moving(nodes, new Set(["in"]))]).toEqual(["in"]);
    expect(drawOrder([card("a", 0, 0), group]).map((n) => n.id)).toEqual([
      "g",
      "a",
    ]);
  });

  it("make a group around what is selected, or an empty one where asked", () => {
    const g = newGroup(
      [card("a", 100, 100), card("b", 300, 200)],
      { x: 0, y: 0 },
      true,
    );
    expect(g).toMatchObject({
      kind: "group",
      x: 60,
      y: 60,
      width: 380,
      height: 220,
    });
    expect(newGroup([], { x: 33, y: 47 }, true)).toMatchObject({
      x: 40,
      y: 40,
    });
  });

  it("copy and paste nodes with new ids where asked; other text is not nodes", () => {
    const text = copyText([card("a", 100, 100), card("b", 200, 160)]);
    const copies = copiedNodes(text);
    expect(copies).toHaveLength(2);
    const placed = pasted(copies ?? [], { x: 0, y: 0 }, false);
    expect(placed.map((n) => [n.x, n.y])).toEqual([
      [0, 0],
      [100, 60],
    ]);
    expect(placed.some((n) => n.id === "a" || n.id === "b")).toBe(false);
    expect(copiedNodes("just words")).toBeNull();
    expect(copiedNodes('{"other": 1}')).toBeNull();
  });

  it("draw every shape", () => {
    for (const { shape } of SHAPES)
      expect(shapePath(shape, 120, 60)).toMatch(/^M.*Z$/);
  });

  it("show which sides and middles line up, merged into one line each", () => {
    const moved = card("m", 0, 100, 200, 40);
    const above = card("a", 0, 0, 200, 40);
    const guides = alignGuides(moved, [above]);
    // Left, middle and right, upright, from the top one's top to the moved one's bottom.
    expect(guides.map((g) => [g.axis, g.at, g.from, g.to])).toEqual([
      ["x", 0, 0, 140],
      ["x", 100, 20, 120],
      ["x", 200, 0, 140],
    ]);
    // A side meets each box at both its corners; a middle at its centre.
    expect(guides[0]?.points).toHaveLength(4);
    expect(guides[1]?.points).toEqual([
      { x: 100, y: 120 },
      { x: 100, y: 20 },
    ]);
    expect(alignGuides(card("m", 7, 300), [above])).toEqual([]);
  });

  it("lay out nodes in a row, a column or a grid, aligned or spread", () => {
    const a = card("a", 0, 0, 100, 40);
    const b = card("b", 300, 50, 60, 80);
    const c = card("c", 120, 200, 80, 20);
    const at = (how: Parameters<typeof arrange>[1]) =>
      Object.fromEntries(arrange([a, b, c], how));
    expect(at("left").b).toMatchObject({ x: 0, y: 50 });
    expect(at("right").a).toMatchObject({ x: 260 });
    expect(at("top").c).toMatchObject({ y: 0 });
    expect(at("bottom").a).toMatchObject({ y: 180 });
    // Left to right in the order they were, 20 apart, tops lined up.
    expect(at("row")).toMatchObject({
      a: { x: 0, y: 0 },
      c: { x: 120, y: 0 },
      b: { x: 220, y: 0 },
    });
    expect(at("column")).toMatchObject({
      a: { y: 0 },
      b: { y: 60 },
      c: { y: 160 },
    });
    // Two columns for three, in cells the size of the biggest.
    expect(at("grid")).toMatchObject({
      a: { x: 0, y: 0 },
      b: { x: 120, y: 0 },
      c: { x: 0, y: 100 },
    });
    // The outer two stay; the one between goes to leave equal gaps.
    expect(at("spread-x")).toMatchObject({
      a: { x: 0 },
      c: { x: 160 },
      b: { x: 300 },
    });
    expect(at("justify-x")).toMatchObject({
      a: { width: 100 },
      b: { width: 100 },
      c: { width: 100 },
    });
    expect(at("justify-y").c).toMatchObject({ height: 80 });
  });

  it("hide what folded groups hold, and find what a group holds directly", () => {
    const outer: CanvasNode = {
      id: "g",
      kind: "group",
      x: 0,
      y: 0,
      width: 600,
      height: 400,
    };
    const inner: CanvasNode = {
      id: "h",
      kind: "group",
      x: 20,
      y: 20,
      width: 200,
      height: 200,
    };
    const nodes = [
      outer,
      inner,
      card("a", 40, 40),
      card("b", 300, 40),
      card("out", 900, 0),
    ];
    expect(directMembers(nodes, outer).map((n) => n.id)).toEqual(["h", "b"]);
    expect([...hiddenIds(nodes)]).toEqual([]);
    expect(
      [...hiddenIds([{ ...outer, collapsed: true }, ...nodes.slice(1)])].sort(),
    ).toEqual(["a", "b", "h"]);
  });

  it("draw the named colours in the theme's shades", () => {
    expect(colorOf("purple")).toBe("var(--mantine-color-violet-4)");
    expect(colorOf("red")).toBe("var(--mantine-color-red-6)");
    expect(colorOf(undefined)).toBe("var(--mantine-color-dark-2)");
  });
});
