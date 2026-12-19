// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, Tooltip } from "@mantine/core";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import classes from "./Canvas.module.css";
import { gridSpacing, HOME, pan, parseView, wheel, type Viewport } from "./viewport";

const PERCENT = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 0 });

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
 * and dragging with the middle or right button moves it around. Where it was
 * left is kept in this browser, by `id`. `children` float above it, such as
 * the title and the toolbar.
 */
export function Canvas({
  id,
  label,
  children,
}: {
  id: string;
  label: string;
  children?: ReactNode;
}) {
  const surface = useRef<HTMLDivElement>(null);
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
  const [drag, setDrag] = useState<{ pointer: number; x: number; y: number } | null>(null);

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
      ref={surface}
      role="application"
      aria-label={label}
      aria-roledescription="canvas"
      className={classes.surface}
      style={style}
      data-panning={drag !== null ? true : undefined}
      onPointerDown={(e) => {
        // Middle or right button: move the canvas.
        if (e.button !== 1 && e.button !== 2) return;
        // No autoscroll from the middle button.
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        setDrag({ pointer: e.pointerId, x: e.clientX, y: e.clientY });
      }}
      onPointerMove={(e) => {
        if (drag?.pointer !== e.pointerId) return;
        const dx = e.clientX - drag.x;
        const dy = e.clientY - drag.y;
        setDrag({ ...drag, x: e.clientX, y: e.clientY });
        setView((v) => pan(v, dx, dy));
      }}
      onPointerUp={(e) => {
        if (drag?.pointer === e.pointerId) setDrag(null);
      }}
      onPointerCancel={() => {
        setDrag(null);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
      }}
    >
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
