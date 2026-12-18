// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createContext, useContext } from "react";

/** The sidebar's width, in pixels, until someone resizes it. */
export const SIDEBAR_WIDTH = 240;
/** The narrowest and widest it can be dragged, open. */
export const SIDEBAR_MIN_WIDTH = 180;
export const SIDEBAR_MAX_WIDTH = 480;
/** Collapsed to its icons. */
export const SIDEBAR_COLLAPSED_WIDTH = 52;
/** Dragged narrower than this, it collapses to icons. */
export const SIDEBAR_COLLAPSE_BELOW = 130;

/** Where dragging the sidebar's edge to `width` leaves it. */
export function resizedSidebar(width: number): { collapsed: boolean; width: number | null } {
  if (width < SIDEBAR_COLLAPSE_BELOW) return { collapsed: true, width: null };
  return {
    collapsed: false,
    width: Math.round(Math.min(SIDEBAR_MAX_WIDTH, Math.max(SIDEBAR_MIN_WIDTH, width))),
  };
}

/** Whether the sidebar shows only icons, for its entries and sections. */
export const SidebarCollapsedContext = createContext(false);

export function useSidebarCollapsed(): boolean {
  return useContext(SidebarCollapsedContext);
}
