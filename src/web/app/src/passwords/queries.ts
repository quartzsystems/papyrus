// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type PasswordView = Schemas["PasswordView"];
export type PasswordDetail = Schemas["PasswordDetail"];
export type PasswordList = Schemas["PasswordList"];
export type Folder = Schemas["FolderView"];
export type CreatePassword = Schemas["CreatePassword"];
export type UpdatePassword = Schemas["UpdatePassword"];
export type OneTimeCode = Schemas["OneTimeCode"];

/** Every password and folder of the organization with this short id. */
export const passwordListQueryOptions = (organization: string) =>
  queryOptions({
    queryKey: [...queryKeys.passwordLists, organization],
    queryFn: async (): Promise<PasswordList> => {
      const { data, error, response } = await api.GET("/api/v1/organizations/{id}/passwords", {
        params: { path: { id: organization } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** One password by short id, without its value. */
export const passwordQueryOptions = (shortId: string) =>
  queryOptions({
    queryKey: [...queryKeys.passwordDetails, shortId],
    queryFn: async (): Promise<PasswordDetail> => {
      const { data, error, response } = await api.GET("/api/v1/passwords/{id}", {
        params: { path: { id: shortId } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Reloads the passwords, and the organization for its sidebar count. */
function useRefresh() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.passwords }),
      queryClient.invalidateQueries({ queryKey: queryKeys.organizationDetails }),
    ]);
}

export function useCreatePassword(organization: string) {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: CreatePassword): Promise<PasswordDetail> => {
      const { data, error, response } = await api.POST("/api/v1/organizations/{id}/passwords", {
        params: { path: { id: organization } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useUpdatePassword() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, body }: { id: string; body: UpdatePassword }): Promise<PasswordDetail> => {
      const { data, error, response } = await api.PATCH("/api/v1/passwords/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** Archives (or with `restore`, restores) passwords one after another. */
export function useSetArchived() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ ids, restore }: { ids: readonly string[]; restore?: boolean }) => {
      for (const id of ids) {
        const params = { params: { path: { id } } };
        const { error, response } = restore
          ? await api.POST("/api/v1/passwords/{id}/restore", params)
          : await api.POST("/api/v1/passwords/{id}/archive", params);
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

export function useSaveFolder(organization: string) {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, name }: { id: string | null; name: string }): Promise<Folder> => {
      const { data, error, response } =
        id === null
          ? await api.POST("/api/v1/organizations/{id}/password-folders", {
              params: { path: { id: organization } },
              body: { name },
            })
          : await api.PATCH("/api/v1/password-folders/{id}", {
              params: { path: { id } },
              body: { name },
            });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** A password's value. Each call is audited; nothing is cached. */
export async function revealPassword(id: string): Promise<string> {
  const { data, error, response } = await api.POST("/api/v1/passwords/{id}/reveal", {
    params: { path: { id } },
  });
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data.password;
}

/** A password's current one-time code. Each call is audited; nothing is cached. */
export async function oneTimeCode(id: string): Promise<OneTimeCode> {
  const { data, error, response } = await api.POST("/api/v1/passwords/{id}/otp", {
    params: { path: { id } },
  });
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data;
}

/** The address to open for a password's URL: `https://` in front when it has no scheme. */
export function openableUrl(url: string): string | null {
  if (url === "") return null;
  return /^https?:\/\//i.test(url) ? url : `https://${url}`;
}

export type AccessOptions = Schemas["AccessOptions"];
export type AccessLevel = Schemas["AccessLevel"];

/** Whom the organization's passwords can be shared with. */
export const accessOptionsQueryOptions = (organization: string) =>
  queryOptions({
    queryKey: [...queryKeys.passwords, "access-options", organization],
    queryFn: async (): Promise<AccessOptions> => {
      const { data, error, response } = await api.GET(
        "/api/v1/organizations/{id}/password-access",
        { params: { path: { id: organization } } },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Moves passwords into a folder, or with `null` out of their folder. */
export function useMovePasswords() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ ids, folder }: { ids: readonly string[]; folder: string | null }) => {
      for (const id of ids) {
        const { error, response } = await api.PATCH("/api/v1/passwords/{id}", {
          params: { path: { id } },
          body: { folder_id: folder },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

/** Deletes folders; their passwords move to the top level. */
export function useDeleteFolders() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (ids: readonly string[]) => {
      for (const id of ids) {
        const { error, response } = await api.DELETE("/api/v1/password-folders/{id}", {
          params: { path: { id } },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}
