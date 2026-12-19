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

/** How wide one side's sidebar may be, in pixels. */
export interface SideLimits {
  /** Until someone resizes it, and after a double-click on its edge. */
  width: number;
  min: number;
  max: number;
  /** Collapsed to its icons. */
  collapsed: number;
  /** Dragged narrower than this, it collapses. */
  collapseBelow: number;
}

/** The left sidebar: an organization's or Admin's entries. */
export const LEFT_SIDEBAR: SideLimits = {
  width: SIDEBAR_WIDTH,
  min: SIDEBAR_MIN_WIDTH,
  max: SIDEBAR_MAX_WIDTH,
  collapsed: SIDEBAR_COLLAPSED_WIDTH,
  collapseBelow: SIDEBAR_COLLAPSE_BELOW,
};

/** The right sidebar a page may ask for, such as a password's. */
export const RIGHT_SIDEBAR: SideLimits = {
  width: 480,
  min: 320,
  max: 800,
  collapsed: SIDEBAR_COLLAPSED_WIDTH,
  collapseBelow: 220,
};

/** Where dragging a sidebar's edge to `width` leaves it. */
export function resizedSidebar(
  width: number,
  limits: SideLimits = LEFT_SIDEBAR,
): { collapsed: boolean; width: number | null } {
  if (width < limits.collapseBelow) return { collapsed: true, width: null };
  return {
    collapsed: false,
    width: Math.round(Math.min(limits.max, Math.max(limits.min, width))),
  };
}

/** Whether the sidebar shows only icons, for its entries and sections. */
export const SidebarCollapsedContext = createContext(false);

export function useSidebarCollapsed(): boolean {
  return useContext(SidebarCollapsedContext);
}
