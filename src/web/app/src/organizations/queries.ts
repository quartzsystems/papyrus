// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { keepPreviousData, queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type OrganizationView = Schemas["OrganizationView"];
export type OrganizationDetail = Schemas["OrganizationDetail"];
export type Location = Schemas["LocationBody"];
/** A type or status as an organization has it. */
export type Label = Schemas["LabelView"];
/** A type or status still offered, with how many organizations have it. */
export type LabelSummary = Schemas["LabelSummary"];
export type LabelKind = "type" | "status";
export type Shortcut = Schemas["ShortcutView"];
export type CreateOrganization = Schemas["CreateOrganization"];
export type UpdateOrganization = Schemas["UpdateOrganization"];

export type SortKey = "name" | "type" | "status" | "favorite";

export interface ListParams {
  q: string;
  sort: SortKey;
  order: "asc" | "desc";
  offset: number;
  limit: number;
}

/** One page of the organizations list. */
export const organizationPageQueryOptions = (params: ListParams) =>
  queryOptions({
    queryKey: [...queryKeys.organizationPages, params],
    queryFn: async () => {
      const { data, error, response } = await api.GET("/api/v1/organizations", {
        params: { query: { ...params, q: params.q === "" ? undefined : params.q } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    placeholderData: keepPreviousData,
  });

/** Your recents and favorites. */
export const shortcutsQueryOptions = queryOptions({
  queryKey: queryKeys.organizationShortcuts,
  queryFn: async () => {
    const { data, error, response } = await api.GET("/api/v1/organizations/shortcuts");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** One organization by short id, with its primary location. Opening it adds it to your recents. */
export const organizationQueryOptions = (shortId: string) =>
  queryOptions({
    queryKey: [...queryKeys.organizationDetails, shortId],
    queryFn: async (): Promise<OrganizationDetail> => {
      const { data, error, response } = await api.GET("/api/v1/organizations/{id}", {
        params: { path: { id: shortId } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

const labelsKey = (kind: LabelKind): readonly string[] =>
  kind === "type" ? queryKeys.organizationTypes : queryKeys.organizationStatuses;

/** The types or the statuses still offered, with how many organizations have each. */
export const labelsQueryOptions = (kind: LabelKind) =>
  queryOptions({
    queryKey: labelsKey(kind),
    queryFn: async (): Promise<LabelSummary[]> => {
      const { data, error, response } =
        kind === "type"
          ? await api.GET("/api/v1/organization-types")
          : await api.GET("/api/v1/organization-statuses");
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

export const typesQueryOptions = labelsQueryOptions("type");
export const statusesQueryOptions = labelsQueryOptions("status");

/** After a change: every organization list, page and shortcut. */
function useRefresh() {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: queryKeys.organizations });
}

export function useCreateOrganization() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: CreateOrganization): Promise<OrganizationDetail> => {
      const { data, error, response } = await api.POST("/api/v1/organizations", { body });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useUpdateOrganization() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdateOrganization }) => {
      const { data, error, response } = await api.PATCH("/api/v1/organizations/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** Archives each organization; stops at the first that fails. */
export function useArchiveOrganizations() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (ids: readonly string[]) => {
      for (const id of ids) {
        const { error, response } = await api.POST("/api/v1/organizations/{id}/archive", {
          params: { path: { id } },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

export function useSetFavorite() {
  const refresh = useRefresh();
  const queryClient = useQueryClient();
  return useMutation({
    // Show the star at once; the lists catch up when they reload.
    onMutate: ({ id, favorite }: { id: string; favorite: boolean }) => {
      queryClient.setQueriesData<Schemas["OrganizationPage"]>(
        { queryKey: queryKeys.organizationPages },
        (page) =>
          page === undefined
            ? page
            : { ...page, items: page.items.map((o) => (o.id === id ? { ...o, favorite } : o)) },
      );
    },
    mutationFn: async ({ id, favorite }: { id: string; favorite: boolean }) => {
      const params = { params: { path: { id } } };
      const { error, response } = favorite
        ? await api.PUT("/api/v1/organizations/{id}/favorite", params)
        : await api.DELETE("/api/v1/organizations/{id}/favorite", params);
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: refresh,
  });
}

/** Sets the logo to an image already made small (see `prepareLogo`), or removes it with `null`. */
export async function saveLogo(id: string, logo: Blob | null): Promise<void> {
  const params = { params: { path: { id } } };
  if (logo === null) {
    const { error, response } = await api.DELETE("/api/v1/organizations/{id}/logo", params);
    if (!response.ok) throw new ApiProblem(response.status, error);
    return;
  }
  const { error, response } = await api.PUT("/api/v1/organizations/{id}/logo", {
    ...params,
    // The image goes as it is, not as JSON.
    body: logo as unknown as number[],
    bodySerializer: (body: unknown) => body as Blob,
    headers: { "Content-Type": logo.type },
  });
  if (!response.ok) throw new ApiProblem(response.status, error);
}

/** Adds a type or status; returns it. */
export function useCreateLabel(kind: LabelKind) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (name: string): Promise<LabelSummary> => {
      const { data, error, response } =
        kind === "type"
          ? await api.POST("/api/v1/organization-types", { body: { name } })
          : await api.POST("/api/v1/organization-statuses", { body: { name } });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: (label) => {
      queryClient.setQueryData<LabelSummary[]>(labelsKey(kind), (old) =>
        [...(old ?? []), label].sort((a, b) => a.name.localeCompare(b.name)),
      );
    },
  });
}

/** After renaming or archiving one: the list, and every organization that shows it. */
function useRefreshLabels(kind: LabelKind) {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: labelsKey(kind) }),
      queryClient.invalidateQueries({ queryKey: queryKeys.organizations }),
    ]);
}

export function useRenameLabel(kind: LabelKind) {
  const refresh = useRefreshLabels(kind);
  return useMutation({
    mutationFn: async ({ id, name }: { id: string; name: string }) => {
      const params = { params: { path: { id } }, body: { name } };
      const { data, error, response } =
        kind === "type"
          ? await api.PATCH("/api/v1/organization-types/{id}", params)
          : await api.PATCH("/api/v1/organization-statuses/{id}", params);
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useArchiveLabel(kind: LabelKind) {
  const refresh = useRefreshLabels(kind);
  return useMutation({
    mutationFn: async (id: string) => {
      const params = { params: { path: { id } } };
      const { error, response } =
        kind === "type"
          ? await api.POST("/api/v1/organization-types/{id}/archive", params)
          : await api.POST("/api/v1/organization-statuses/{id}/archive", params);
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: refresh,
  });
}
