// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../../api/client";
import { ApiProblem } from "../../api/problem";
import { queryKeys } from "../../api/queryKeys";

export type OrganizationHome = Schemas["OrganizationHome"];
export type HomeItem = Schemas["HomeItemView"];
export type ActivityEntry = Schemas["ActivityEntry"];

/** An organization's Quick Notes and dashboard, by short id. */
export const homeQueryOptions = (organization: string) =>
  queryOptions({
    queryKey: [...queryKeys.organizationHome, organization],
    queryFn: async (): Promise<OrganizationHome> => {
      const { data, error, response } = await api.GET("/api/v1/organizations/{id}/home", {
        params: { path: { id: organization } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** An organization's latest `limit` changes, newest first. */
export const activityQueryOptions = (organization: string, limit: number) =>
  queryOptions({
    queryKey: [...queryKeys.organizationActivity, organization, limit],
    queryFn: async (): Promise<ActivityEntry[]> => {
      const { data, error, response } = await api.GET("/api/v1/organizations/{id}/activity", {
        params: { path: { id: organization }, query: { limit } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Replaces an organization's Quick Notes (by its id). */
export function useSetQuickNotes(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (quickNotes: string) => {
      const { error, response } = await api.PUT("/api/v1/organizations/{id}/quick-notes", {
        params: { path: { id } },
        body: { quick_notes: quickNotes },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.organizationHome }),
        queryClient.invalidateQueries({ queryKey: queryKeys.organizationActivity }),
      ]),
  });
}
