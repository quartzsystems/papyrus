// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  IconCategory,
  IconDatabaseExport,
  IconDatabaseImport,
  IconFlag,
  IconHistory,
  IconLayoutSidebar,
  IconProgressCheck,
  IconSettings,
  IconTags,
  IconUserShield,
  IconUsers,
  IconUsersGroup,
} from "@tabler/icons-react";
import { can, type ServerPermission } from "../auth/permissions";

export interface AdminPage {
  label: string;
  to:
    | "/admin/settings"
    | "/admin/users"
    | "/admin/roles"
    | "/admin/groups"
    | "/admin/activity-logs"
    | "/admin/import"
    | "/admin/export"
    | "/admin/organization-sidebar"
    | "/admin/organization-types"
    | "/admin/organization-statuses"
    | "/admin/password-categories"
    | "/admin/document-statuses";
  icon: typeof IconSettings;
  /** The sidebar group it is listed under, if any; grouped pages come last. */
  section?: "Default Types";
  /** Shown only to users with this permission. */
  requires: ServerPermission;
}

/** The Admin section's pages, in order. Adding one is one line here. */
export const ADMIN_PAGES: readonly AdminPage[] = [
  {
    label: "Settings",
    to: "/admin/settings",
    icon: IconSettings,
    requires: "settings.manage",
  },
  {
    label: "Users",
    to: "/admin/users",
    icon: IconUsers,
    requires: "users.manage",
  },
  {
    label: "Roles",
    to: "/admin/roles",
    icon: IconUserShield,
    requires: "roles.manage",
  },
  {
    label: "Groups",
    to: "/admin/groups",
    icon: IconUsersGroup,
    requires: "groups.manage",
  },
  {
    label: "Activity Logs",
    to: "/admin/activity-logs",
    icon: IconHistory,
    requires: "activity_logs.view",
  },
  {
    label: "Import Data",
    to: "/admin/import",
    icon: IconDatabaseImport,
    requires: "data.import",
  },
  {
    label: "Export Data",
    to: "/admin/export",
    icon: IconDatabaseExport,
    requires: "data.export",
  },
  {
    label: "Organization Sidebar",
    to: "/admin/organization-sidebar",
    icon: IconLayoutSidebar,
    requires: "settings.manage",
  },
  {
    label: "Organization Types",
    to: "/admin/organization-types",
    icon: IconCategory,
    requires: "settings.manage",
    section: "Default Types",
  },
  {
    label: "Organization Statuses",
    to: "/admin/organization-statuses",
    icon: IconProgressCheck,
    requires: "settings.manage",
    section: "Default Types",
  },
  {
    label: "Password Categories",
    to: "/admin/password-categories",
    icon: IconTags,
    requires: "settings.manage",
    section: "Default Types",
  },
  {
    label: "Document Statuses",
    to: "/admin/document-statuses",
    icon: IconFlag,
    requires: "settings.manage",
    section: "Default Types",
  },
];

/** The Admin pages a user with `permissions` may open. */
export function adminPagesFor(
  permissions: readonly ServerPermission[],
): AdminPage[] {
  return ADMIN_PAGES.filter((page) => can(permissions, page.requires));
}
