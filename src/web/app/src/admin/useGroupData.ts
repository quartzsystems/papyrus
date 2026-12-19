// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useQueries } from "@tanstack/react-query";
import { groupsQueryOptions } from "./groupsQueries";
import { organizationsQueryOptions } from "./organizationsQuery";
import { usersQueryOptions } from "./users";

/** Groups with the users and organizations they refer to. */
export function useGroupData() {
  return useQueries({
    queries: [groupsQueryOptions, usersQueryOptions, organizationsQueryOptions],
    combine: ([groups, users, organizations]) => ({
      isPending: groups.isPending || users.isPending || organizations.isPending,
      error: groups.error ?? users.error ?? organizations.error,
      data:
        groups.data !== undefined &&
        users.data !== undefined &&
        organizations.data !== undefined
          ? {
              groups: groups.data,
              users: users.data,
              organizations: organizations.data,
            }
          : undefined,
    }),
  });
}
