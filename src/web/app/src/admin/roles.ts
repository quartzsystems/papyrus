// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { User } from "../auth/session";

/** How a role is shown. */
export const ROLE_LABELS: Record<User["role"], string> = {
  admin: "Administrator",
  member: "Member",
};
