// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

/** Every TanStack Query key, in one place. */
export const queryKeys = {
  session: ["session"],
  adminPing: ["admin", "ping"],
  users: ["users"],
  roles: ["roles"],
  groups: ["groups"],
  organizations: ["organizations"],
} as const;
