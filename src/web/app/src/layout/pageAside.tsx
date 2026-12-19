// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createContext, useContext, useEffect, type ReactNode } from "react";
import { createPortal } from "react-dom";

/** The right sidebar's place in the layout, for a page to fill. */
export interface AsideSlot {
  /** Where its content goes, once the layout has drawn it. */
  target: HTMLElement | null;
  collapsed: boolean;
  expand: () => void;
  /** Shows the sidebar, named `label`, until the returned function runs. */
  open: (label: string) => () => void;
}

export const AsideContext = createContext<AsideSlot | null>(null);

/**
 * Shows `children` in the right sidebar, full height beside the page, while
 * it is mounted. It is drawn by the layout (`AppFrame`), which resizes and
 * collapses it.
 */
export function PageAside({ label, children }: { label: string; children: ReactNode }) {
  const slot = useContext(AsideContext);
  const open = slot?.open;
  useEffect(() => open?.(label), [open, label]);
  if (slot?.target == null) return null;
  return createPortal(children, slot.target);
}

/** Whether the right sidebar shows only its icons, and how to open it again. */
export function useAside(): { collapsed: boolean; expand: () => void } {
  const slot = useContext(AsideContext);
  return { collapsed: slot?.collapsed ?? false, expand: slot?.expand ?? (() => undefined) };
}
