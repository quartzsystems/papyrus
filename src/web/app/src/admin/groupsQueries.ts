// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Admin / Groups: the groups and the changes that can be made to them.

import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import { useRefreshSession } from "../auth/useRefreshSession";

export type Group = Schemas["GroupView"];
export type GroupBody = Schemas["GroupBody"];

/** GET /api/v1/groups: every group, by name. */
export const groupsQueryOptions = queryOptions({
  queryKey: queryKeys.groups,
  queryFn: async (): Promise<Group[]> => {
    const { data, error, response } = await api.GET("/api/v1/groups");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** After a change: the groups, the users (their groups), and your own access. */
function useRefresh() {
  const queryClient = useQueryClient();
  const refreshSession = useRefreshSession();
  return async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.groups }),
      queryClient.invalidateQueries({ queryKey: queryKeys.users }),
      refreshSession(),
    ]);
  };
}

export function useCreateGroup() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: GroupBody): Promise<Group> => {
      const { data, error, response } = await api.POST("/api/v1/groups", {
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useUpdateGroup() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({
      id,
      body,
    }: {
      id: string;
      body: GroupBody;
    }): Promise<Group> => {
      const { data, error, response } = await api.PUT("/api/v1/groups/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useDeleteGroup() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (id: string): Promise<void> => {
      const { error, response } = await api.DELETE("/api/v1/groups/{id}", {
        params: { path: { id } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: refresh,
  });
}
