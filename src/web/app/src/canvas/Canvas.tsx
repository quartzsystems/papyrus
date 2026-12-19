// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, Tooltip } from "@mantine/core";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import classes from "./Canvas.module.css";
import { gridSpacing, HOME, pan, wheel, type Viewport } from "./viewport";

const PERCENT = new Intl.NumberFormat(undefined, { style: "percent", maximumFractionDigits: 0 });

/**
 * An endless dot grid, without scrollbars. Scroll moves it up and down,
 * Shift+scroll sideways, Ctrl+scroll (or a pinch) zooms around the pointer,
 * and dragging with the middle or right button moves it around. `children`
 * float above it, such as the title.
 */
export function Canvas({ label, children }: { label: string; children?: ReactNode }) {
  const surface = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<Viewport>(HOME);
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

  const spacing = gridSpacing(view.zoom);
  const style = {
    "--grid-size": `${String(spacing)}px`,
    "--grid-x": `${String(view.x % spacing)}px`,
    "--grid-y": `${String(view.y % spacing)}px`,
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
