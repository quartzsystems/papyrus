// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { ComponentType } from "react";
import type { Permission } from "../auth/permissions";
import { AdminSidebar } from "./AdminSidebar";
import { OrganizationSidebar } from "./OrganizationSidebar";

interface Sidebar {
  /** Shown only to users with this permission. */
  requires?: Permission;
  Content: ComponentType;
}

/**
 * The sidebars a route can ask for with `staticData.sidebar`. A section that
 * wants one adds it here.
 */
const ALL = {
  admin: { requires: "admin.access", Content: AdminSidebar },
  organization: { Content: OrganizationSidebar },
} satisfies Record<string, Sidebar>;

export type SidebarName = keyof typeof ALL;

export const SIDEBARS: Readonly<Record<SidebarName, Sidebar>> = ALL;
