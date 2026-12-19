// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// How roles and permissions are named and described. The server knows them by
// key only; every word the user reads is here.

import type { Schemas } from "../api/client";
import type { ServerPermission } from "../auth/permissions";

export type RoleKey = Schemas["RoleView"];
export type BuiltInRoleKey = Exclude<RoleKey, "custom">;

interface Described {
  label: string;
  description: string;
}

/** The built-in roles, from most to least powerful. */
export const BUILT_IN_ROLES: Readonly<Record<BuiltInRoleKey, Described>> = {
  admin: {
    label: "Administrator",
    description:
      "Full control of Papyrus, every organization and all settings.",
  },
  manager: {
    label: "Manager",
    description:
      "Manages users and groups, and creates, edits and deletes documentation.",
  },
  editor: {
    label: "Editor",
    description:
      "Creates, edits and deletes documentation in their organizations.",
  },
  creator: {
    label: "Creator",
    description:
      "Creates and edits documentation in their organizations, but deletes nothing.",
  },
  read_only: {
    label: "Read-only",
    description: "Views documentation in their organizations.",
  },
};

export const BUILT_IN_ORDER: readonly BuiltInRoleKey[] = [
  "admin",
  "manager",
  "editor",
  "creator",
  "read_only",
];

interface PermissionInfo extends Described {
  key: ServerPermission;
}

export interface PermissionSection {
  title: string;
  /** Applies to every permission in the section. */
  note?: string;
  /** Only administrators have these; custom roles cannot. */
  administratorOnly?: boolean;
  permissions: readonly PermissionInfo[];
}

/** Every permission, grouped as the role pages show them. */
export const PERMISSION_SECTIONS: readonly PermissionSection[] = [
  {
    title: "Documentation",
    note: "In the organizations they can access.",
    permissions: [
      {
        key: "documentation.create",
        label: "Create",
        description: "Add new documentation.",
      },
      {
        key: "documentation.edit",
        label: "Edit",
        description: "Change existing documentation.",
      },
      {
        key: "documentation.delete",
        label: "Delete",
        description: "Delete documentation.",
      },
      {
        key: "documentation.permissions",
        label: "Set Access",
        description: "Decide who can see individual items.",
      },
    ],
  },
  {
    title: "Organizations",
    permissions: [
      {
        key: "organizations.create",
        label: "Create",
        description: "Add organizations. Needs access to all organizations.",
      },
      {
        key: "organizations.edit",
        label: "Edit",
        description: "Rename the organizations they can access.",
      },
      {
        key: "organizations.archive",
        label: "Archive",
        description: "Archive the organizations they can access.",
      },
    ],
  },
  {
    title: "Administration",
    permissions: [
      {
        key: "users.manage",
        label: "Manage Users",
        description: "Add, edit and delete users, except administrators.",
      },
      {
        key: "groups.manage",
        label: "Manage Groups",
        description: "Create groups, and edit the groups they belong to.",
      },
      {
        key: "activity_logs.view",
        label: "View Activity Logs",
        description: "See who did what.",
      },
      {
        key: "data.import",
        label: "Import Data",
        description:
          "Bring in data from elsewhere. Needs access to all organizations.",
      },
    ],
  },
  {
    title: "Administrators Only",
    administratorOnly: true,
    permissions: [
      {
        key: "data.export",
        label: "Export Data",
        description: "Export everything.",
      },
      {
        key: "roles.manage",
        label: "Manage Roles",
        description: "Create and change custom roles.",
      },
      {
        key: "settings.manage",
        label: "Change Settings",
        description: "Change how Papyrus works for everyone.",
      },
      {
        key: "administrators.manage",
        label: "Manage Administrators",
        description: "Make, change and delete administrators.",
      },
    ],
  },
];

/** The permissions a custom role may have. */
export const GRANTABLE: readonly ServerPermission[] =
  PERMISSION_SECTIONS.filter((s) => s.administratorOnly !== true).flatMap((s) =>
    s.permissions.map((p) => p.key),
  );

/** How many of the grantable permissions a list has, for summaries. */
export const GRANTABLE_COUNT = GRANTABLE.length;
