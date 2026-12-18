// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { User } from "./session";

/** A user's full name: first and last name joined by a space. */
export function displayName(user: Pick<User, "first_name" | "last_name">): string {
  return [user.first_name, user.last_name]
    .map((part) => part.trim())
    .filter((part) => part !== "")
    .join(" ");
}
