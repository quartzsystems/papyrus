// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The Admin list of password categories: suggested in every organization's
// password form. A password's category stays free text.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type PasswordCategorySummary = Schemas["PasswordCategorySummary"];

/** The categories still offered, with how many passwords have each. */
export const passwordCategoriesQueryOptions = queryOptions({
  queryKey: queryKeys.passwordCategories,
  queryFn: async (): Promise<PasswordCategorySummary[]> => {
    const { data, error, response } = await api.GET("/api/v1/password-categories");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** After a change: the list, and every password list and password that shows one. */
function useRefresh() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.passwordCategories }),
      queryClient.invalidateQueries({ queryKey: queryKeys.passwords }),
    ]);
}

export function useCreatePasswordCategory() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (name: string): Promise<PasswordCategorySummary> => {
      const { data, error, response } = await api.POST("/api/v1/password-categories", {
        body: { name },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** Renames one, and with it every password that has its old name. */
export function useRenamePasswordCategory() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, name }: { id: string; name: string }) => {
      const { data, error, response } = await api.PATCH("/api/v1/password-categories/{id}", {
        params: { path: { id } },
        body: { name },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useArchivePasswordCategory() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (id: string) => {
      const { error, response } = await api.POST("/api/v1/password-categories/{id}/archive", {
        params: { path: { id } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: refresh,
  });
}

/**
 * The Category field's suggestions: the Admin list first, then the ones only
 * this organization uses, each once whatever its case.
 */
export function categoryOptions(
  standard: readonly string[],
  used: readonly string[],
): { group: string; items: string[] }[] {
  const seen = new Set(standard.map((c) => c.toLowerCase()));
  const own = used.filter((c) => {
    const key = c.toLowerCase();
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  return [
    { group: "Standard", items: [...standard] },
    { group: "Used in this organization", items: own },
  ].filter((g) => g.items.length > 0);
}
