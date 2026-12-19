// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The Admin list of document statuses: each shown as a dot of its color
// beside the documents that have it.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type DocumentStatusSummary = Schemas["DocumentStatusSummary"];
export type DocumentStatusRef = Schemas["DocumentStatusRef"];

/** The colors a status's dot can have: the theme's palette, as the server takes them. */
export const STATUS_COLORS = [
  "gray",
  "red",
  "pink",
  "grape",
  "violet",
  "indigo",
  "blue",
  "cyan",
  "teal",
  "green",
  "lime",
  "yellow",
  "orange",
] as const;

/** A status color as a CSS value: the palette's shade for dots. */
export const statusColor = (color: string) => `var(--mantine-color-${color}-6)`;

/** The statuses still offered, with how many documents have each. */
export const documentStatusesQueryOptions = queryOptions({
  queryKey: queryKeys.documentStatuses,
  queryFn: async (): Promise<DocumentStatusSummary[]> => {
    const { data, error, response } = await api.GET("/api/v1/document-statuses");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** After a change: the list, and every document list that shows one. */
function useRefresh() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.documentStatuses }),
      queryClient.invalidateQueries({ queryKey: queryKeys.documents }),
    ]);
}

export function useCreateDocumentStatus() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: { name: string; color: string }): Promise<DocumentStatusSummary> => {
      const { data, error, response } = await api.POST("/api/v1/document-statuses", { body });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** Renames one or changes its color; documents that have it show the change. */
export function useUpdateDocumentStatus() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, ...body }: { id: string; name?: string; color?: string }) => {
      const { data, error, response } = await api.PATCH("/api/v1/document-statuses/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useArchiveDocumentStatus() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (id: string) => {
      const { error, response } = await api.POST("/api/v1/document-statuses/{id}/archive", {
        params: { path: { id } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: refresh,
  });
}
