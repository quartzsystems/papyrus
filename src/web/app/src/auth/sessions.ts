// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// One's own sessions: GET /api/v1/me/sessions and DELETE /api/v1/me/sessions/{id}.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type MySession = Schemas["SessionView"];

export const mySessionsQueryOptions = queryOptions({
  queryKey: queryKeys.mySessions,
  queryFn: async (): Promise<MySession[]> => {
    const { data, error, response } = await api.GET("/api/v1/me/sessions");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** Ends one of the user's other sessions; the list is read again. */
export function useRevokeSession() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (id: string): Promise<void> => {
      const { error, response } = await api.DELETE("/api/v1/me/sessions/{id}", {
        params: { path: { id } },
      });
      // Already gone is what was wanted.
      if (!response.ok && response.status !== 404) throw new ApiProblem(response.status, error);
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: queryKeys.mySessions }),
  });
}
