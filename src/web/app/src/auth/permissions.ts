// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The only place the UI decides what a user may do. Everything (header tabs,
// route guards, later screens) asks `can`; nothing compares roles itself. The
// server decides for real; this only keeps the UI from offering what it would
// refuse.

import type { User } from "./session";

type Subject = Pick<User, "role">;

const RULES = {
  "admin.access": (user: Subject) => user.role === "admin",
} satisfies Record<string, (user: Subject) => boolean>;

export type Permission = keyof typeof RULES;

export function can(user: Subject, permission: Permission): boolean {
  return RULES[permission](user);
}
