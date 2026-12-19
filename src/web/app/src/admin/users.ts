// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Admin / Users: the user list and the changes an administrator can make.

import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import { type User } from "../auth/session";
import { useRefreshSession } from "../auth/useRefreshSession";

export type CreateUser = Schemas["CreateUser"];
export type UpdateUser = Schemas["UpdateUser"];

/** GET /api/v1/users: all active users, by last name. */
export const usersQueryOptions = queryOptions({
  queryKey: queryKeys.users,
  queryFn: async (): Promise<User[]> => {
    const { data, error, response } = await api.GET("/api/v1/users");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** After a change: the list again, and the header's user if it was you. */
function useRefresh() {
  const queryClient = useQueryClient();
  const refreshSession = useRefreshSession();
  return async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.users }),
      refreshSession(),
    ]);
  };
}

export function useCreateUser() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: CreateUser): Promise<User> => {
      const { data, error, response } = await api.POST("/api/v1/users", {
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useUpdateUser() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({
      id,
      body,
    }: {
      id: string;
      body: UpdateUser;
    }): Promise<User> => {
      const { data, error, response } = await api.PATCH("/api/v1/users/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useDeleteUser() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (id: string): Promise<void> => {
      const { error, response } = await api.DELETE("/api/v1/users/{id}", {
        params: { path: { id } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: refresh,
  });
}

/** POST /api/v1/users/{id}/mfa/reset: their second factor off, and signed out. */
export function useResetUserMfa() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (id: string): Promise<void> => {
      const { error, response } = await api.POST(
        "/api/v1/users/{id}/mfa/reset",
        {
          params: { path: { id } },
        },
      );
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: refresh,
  });
}

/**
 * POST /api/v1/users/{id}/password: a temporary password for someone else.
 * They must replace it when they sign in, it expires after 7 days, and they
 * are signed out now.
 */
export function useResetUserPassword() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({
      id,
      password,
    }: {
      id: string;
      password: string;
    }): Promise<void> => {
      const { error, response } = await api.POST(
        "/api/v1/users/{id}/password",
        {
          params: { path: { id } },
          body: { password },
        },
      );
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: refresh,
  });
}
