// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useQueries } from "@tanstack/react-query";
import { groupsQueryOptions } from "./groupsQueries";
import { organizationsQueryOptions } from "./organizationsQuery";
import { rolesQueryOptions } from "./rolesQueries";
import { usersQueryOptions } from "./users";

/** Users with the roles, groups and organizations they refer to. */
export function useUserData() {
  return useQueries({
    queries: [
      usersQueryOptions,
      rolesQueryOptions,
      groupsQueryOptions,
      organizationsQueryOptions,
    ],
    combine: ([users, roles, groups, organizations]) => ({
      isPending:
        users.isPending ||
        roles.isPending ||
        groups.isPending ||
        organizations.isPending,
      error: users.error ?? roles.error ?? groups.error ?? organizations.error,
      data:
        users.data !== undefined &&
        roles.data !== undefined &&
        groups.data !== undefined &&
        organizations.data !== undefined
          ? {
              users: users.data,
              roles: roles.data,
              groups: groups.data,
              organizations: organizations.data,
            }
          : undefined,
    }),
  });
}
