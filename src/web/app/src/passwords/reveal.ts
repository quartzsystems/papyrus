// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Keeping revealed values from lingering: on screen, and on the clipboard.

import { useEffect, useRef } from "react";

/** How long a shown value stays on screen, and a copied one on the clipboard. */
export const REVEAL_MS = 30_000;

/**
 * While `active`, calls `hide` after {@link REVEAL_MS}, or at once when the tab
 * is hidden or the page is left. Leaving the route unmounts the value anyway.
 */
export function useAutoHide(active: boolean, hide: () => void): void {
  const latest = useRef(hide);
  useEffect(() => {
    latest.current = hide;
  });
  useEffect(() => {
    if (!active) return;
    const run = () => {
      latest.current();
    };
    const timer = window.setTimeout(run, REVEAL_MS);
    const onVisibility = () => {
      if (document.visibilityState === "hidden") run();
    };
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("pagehide", run);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("pagehide", run);
    };
  }, [active]);
}

/**
 * After {@link REVEAL_MS}, empties the clipboard if it still holds `copied`.
 * If the clipboard cannot be read (the browser asks, or refuses), it is left
 * alone: what it holds then may be something else the user copied since.
 */
export function clearClipboardLater(copied: string): void {
  window.setTimeout(() => {
    void (async () => {
      let now: string;
      try {
        now = await navigator.clipboard.readText();
      } catch {
        return;
      }
      if (now === copied) await navigator.clipboard.writeText("").catch(() => undefined);
    })();
  }, REVEAL_MS);
}
