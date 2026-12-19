// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, Tooltip } from "@mantine/core";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import classes from "./Canvas.module.css";
import {
  edgePan,
  fitView,
  gridSpacing,
  HOME,
  pan,
  parseView,
  screenBox,
  toWorld,
  wheel,
  type Point,
  type Viewport,
} from "./viewport";

/** What the layer is drawn with. */
export interface CanvasHelpers {
  view: Viewport;
  /** Where on the canvas a pointer event is. */
  toCanvas: (e: { clientX: number; clientY: number }) => Point;
  /** The surface's size, in pixels. */
  size: () => { width: number; height: number };
  /** The box being dragged out to select, corner to corner on the canvas. */
  selection: { from: Point; to: Point; adding: boolean } | null;
  /** Moves and zooms the view to show `box` whole. */
  zoomTo: (box: {
    x: number;
    y: number;
    width: number;
    height: number;
  }) => void;
}

const PERCENT = new Intl.NumberFormat(undefined, {
  style: "percent",
  maximumFractionDigits: 0,
});

const storageKey = (id: string) => `papyrus.canvas.${id}.view`;

function savedView(id: string): Viewport {
  try {
    return parseView(localStorage.getItem(storageKey(id)));
  } catch {
    return HOME;
  }
}

/**
 * An endless dot grid, without scrollbars. Scroll moves it up and down,
 * Shift+scroll sideways, Ctrl+scroll (or a pinch) zooms around the pointer,
 * dragging with the middle or right button moves it around, and dragging with
 * the left one draws a selection box. Where it was
 * left is kept in this browser, by `id`. `children` float above it, such as
 * the title and the toolbar.
 */
export function Canvas({
  id,
  label,
  layer,
  onSelect,
  onMenu,
  children,
}: {
  id: string;
  label: string;
  /** What lies on the canvas, drawn above the grid and under `children`. */
  layer?: (helpers: CanvasHelpers) => ReactNode;
  /**
   * A box dragged on the grid with the left button, from one corner to the
   * other on the canvas; a click is a box with no size. `adding` with Shift
   * or Ctrl held.
   */
  onSelect?: (from: Point, to: Point, adding: boolean) => void;
  /** A right click that did not move the canvas: where on the canvas, and on the surface. */
  onMenu?: (at: Point, screen: { x: number; y: number }) => void;
  children?: ReactNode;
}) {
  const surface = useRef<HTMLDivElement>(null);
  // The surface as state too, for the layer's helpers, which read it later.
  const [surfaceEl, setSurfaceEl] = useState<HTMLDivElement | null>(null);
  const attach = useCallback((el: HTMLDivElement | null) => {
    surface.current = el;
    setSurfaceEl(el);
  }, []);
  const [view, setView] = useState<Viewport>(() => savedView(id));

  // Kept a moment after it stops moving, not on every step.
  useEffect(() => {
    const timer = window.setTimeout(() => {
      try {
        localStorage.setItem(storageKey(id), JSON.stringify(view));
      } catch {
        // Storage may be full or turned off; the view is then not kept.
      }
    }, 300);
    return () => {
      window.clearTimeout(timer);
    };
  }, [id, view]);
  const [drag, setDrag] = useState<{
    pointer: number;
    x: number;
    y: number;
    /** How far it has moved in all, in pixels, to tell a click from a drag. */
    moved: number;
  } | null>(null);
  // Its corners are on the canvas, so it stays put if the view moves under it.
  const [selecting, setSelecting] = useState<{
    pointer: number;
    from: Point;
    to: Point;
    adding: boolean;
  } | null>(null);

  // Where the pointer is on the surface while selecting, and the view as of
  // now, for the frames that move the canvas at its edges.
  const pointer = useRef<{ x: number; y: number } | null>(null);
  const viewNow = useRef(view);
  useEffect(() => {
    viewNow.current = view;
  }, [view]);

  const pointAt = (
    e: { clientX: number; clientY: number },
    view: Viewport,
  ): Point => {
    const box = surface.current?.getBoundingClientRect();
    const at = {
      x: e.clientX - (box?.left ?? 0),
      y: e.clientY - (box?.top ?? 0),
    };
    pointer.current = at;
    return toWorld(view, at.x, at.y);
  };

  // Dragging a selection to an edge, or past it, moves the canvas that way,
  // and the selection grows with it.
  const isSelecting = selecting !== null;
  useEffect(() => {
    if (!isSelecting) return;
    let frame = 0;
    const step = () => {
      const el = surface.current;
      const at = pointer.current;
      if (el !== null && at !== null) {
        const { dx, dy } = edgePan(at.x, at.y, el.clientWidth, el.clientHeight);
        if (dx !== 0 || dy !== 0) {
          const next = pan(viewNow.current, dx, dy);
          viewNow.current = next;
          setView(next);
          setSelecting((s) => s && { ...s, to: toWorld(next, at.x, at.y) });
        }
      }
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [isSelecting]);

  // React's wheel listener is passive: the page would scroll, or the browser
  // zoom, as well. This one is not.
  useEffect(() => {
    const el = surface.current;
    if (el === null) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const box = el.getBoundingClientRect();
      const px = e.clientX - box.left;
      const py = e.clientY - box.top;
      setView((v) => wheel(v, e, px, py));
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      el.removeEventListener("wheel", onWheel);
    };
  }, []);

  // Whole pixels: dots between pixels blur, and shimmer as the grid moves.
  const spacing = Math.round(gridSpacing(view.zoom));
  const style = {
    "--grid-size": `${String(spacing)}px`,
    "--grid-x": `${String(Math.round(view.x) % spacing)}px`,
    "--grid-y": `${String(Math.round(view.y) % spacing)}px`,
  } as CSSProperties;

  return (
    <div
      ref={attach}
      role="application"
      aria-label={label}
      aria-roledescription="canvas"
      className={classes.surface}
      style={style}
      data-panning={drag !== null ? true : undefined}
      data-selecting={selecting !== null ? true : undefined}
      onPointerDown={(e) => {
        // Left button on the grid itself, not on what floats over it: select.
        if (e.button === 0) {
          if (e.target !== e.currentTarget) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          const at = pointAt(e, view);
          setSelecting({
            pointer: e.pointerId,
            from: at,
            to: at,
            adding: e.shiftKey || e.ctrlKey || e.metaKey,
          });
          return;
        }
        // Middle or right button: move the canvas.
        if (e.button !== 1 && e.button !== 2) return;
        // No autoscroll from the middle button.
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        setDrag({ pointer: e.pointerId, x: e.clientX, y: e.clientY, moved: 0 });
      }}
      onPointerMove={(e) => {
        if (selecting?.pointer === e.pointerId) {
          setSelecting({ ...selecting, to: pointAt(e, view) });
          return;
        }
        if (drag?.pointer !== e.pointerId) return;
        const dx = e.clientX - drag.x;
        const dy = e.clientY - drag.y;
        setDrag({
          ...drag,
          x: e.clientX,
          y: e.clientY,
          moved: drag.moved + Math.hypot(dx, dy),
        });
        setView((v) => pan(v, dx, dy));
      }}
      onPointerUp={(e) => {
        if (drag?.pointer === e.pointerId) {
          setDrag(null);
          // A right click, not a drag: the menu.
          if (e.button === 2 && drag.moved < 4 && onMenu !== undefined) {
            const box = surface.current?.getBoundingClientRect();
            const screen = {
              x: e.clientX - (box?.left ?? 0),
              y: e.clientY - (box?.top ?? 0),
            };
            onMenu(toWorld(view, screen.x, screen.y), screen);
          }
        }
        if (selecting?.pointer === e.pointerId) {
          setSelecting(null);
          onSelect?.(selecting.from, selecting.to, selecting.adding);
        }
      }}
      onPointerCancel={() => {
        setDrag(null);
        setSelecting(null);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
      }}
    >
      {layer?.({
        view,
        toCanvas: (e) => {
          const box = surfaceEl?.getBoundingClientRect();
          return toWorld(
            view,
            e.clientX - (box?.left ?? 0),
            e.clientY - (box?.top ?? 0),
          );
        },
        size: () => ({
          width: surfaceEl?.clientWidth ?? 0,
          height: surfaceEl?.clientHeight ?? 0,
        }),
        selection: selecting,
        zoomTo: (box) => {
          setView(
            fitView(
              box,
              surfaceEl?.clientWidth ?? 0,
              surfaceEl?.clientHeight ?? 0,
            ),
          );
        },
      })}
      {selecting !== null && (
        <div
          className={classes.selection}
          data-testid="canvas-selection"
          style={screenBox(view, selecting.from, selecting.to)}
        />
      )}
      {children}
      <div className={classes.zoom}>
        <Tooltip label="Back to 100%" openDelay={400}>
          <Button
            variant="default"
            size="compact-xs"
            aria-label={`Zoom ${PERCENT.format(view.zoom)}, back to 100%`}
            onClick={() => {
              setView(HOME);
            }}
          >
            {PERCENT.format(view.zoom)}
          </Button>
        </Tooltip>
      </div>
    </div>
  );
}

export { classes as canvasClasses };
