// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Admin / Roles: the roles and the changes an administrator can make.

import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import { useRefreshSession } from "../auth/useRefreshSession";
import type { BuiltInRoleKey } from "./roles";

export type Roles = Schemas["RolesView"];
export type CustomRole = Schemas["CustomRoleView"];
export type RoleBody = Schemas["RoleBody"];

/** GET /api/v1/roles: the built-in roles and the custom ones. */
export const rolesQueryOptions = queryOptions({
  queryKey: queryKeys.roles,
  queryFn: async (): Promise<Roles> => {
    const { data, error, response } = await api.GET("/api/v1/roles");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** After a change: the roles, the users (their roles), and your own permissions. */
function useRefresh() {
  const queryClient = useQueryClient();
  const refreshSession = useRefreshSession();
  return async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.roles }),
      queryClient.invalidateQueries({ queryKey: queryKeys.users }),
      refreshSession(),
    ]);
  };
}

export function useCreateRole() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: RoleBody): Promise<CustomRole> => {
      const { data, error, response } = await api.POST("/api/v1/roles", {
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useUpdateRole() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({
      id,
      body,
    }: {
      id: string;
      body: RoleBody;
    }): Promise<CustomRole> => {
      const { data, error, response } = await api.PUT("/api/v1/roles/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useDeleteRole() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({
      id,
      replacement,
    }: {
      id: string;
      replacement: Exclude<BuiltInRoleKey, "admin">;
    }): Promise<void> => {
      const { error, response } = await api.DELETE("/api/v1/roles/{id}", {
        params: { path: { id }, query: { replacement } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: refresh,
  });
}
