// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The only place the UI decides what a user may do. Everything (header tabs,
// route guards, later screens) asks `can`; nothing compares roles itself. The
// server sends the signed-in user's permissions and decides for real; this
// only keeps the UI from offering what it would refuse.

import type { Schemas } from "../api/client";

/** A permission as the server names it. */
export type ServerPermission = Schemas["PermissionView"];

/** What `can` answers: a server permission, or "admin.access" (any part of Admin). */
export type Permission = ServerPermission | "admin.access";

/** The permissions that open part of Admin. */
const ADMINISTRATION: readonly ServerPermission[] = [
  "users.manage",
  "groups.manage",
  "activity_logs.view",
  "data.import",
  "data.export",
  "roles.manage",
  "settings.manage",
  "administrators.manage",
];

export function can(permissions: readonly ServerPermission[], permission: Permission): boolean {
  if (permission === "admin.access") {
    return permissions.some((p) => ADMINISTRATION.includes(p));
  }
  return permissions.includes(permission);
}
