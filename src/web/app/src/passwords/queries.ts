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
export type Revision = Schemas["RevisionView"];
export type PasswordRevision = Schemas["PasswordRevision"];
export type Attachment = Schemas["AttachmentView"];
export type RelatedItem = Schemas["RelatedItemView"];
export type OrganizationItem = Schemas["ItemView"];
export type ItemKind = Schemas["ItemKind"];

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
      // An embedded password is shown in its document.
      queryClient.invalidateQueries({ queryKey: queryKeys.documentPasswords }),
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
    mutationFn: async ({
      id,
      name,
      parent = null,
    }: {
      id: string | null;
      name: string;
      parent?: string | null;
    }): Promise<Folder> => {
      const { data, error, response } =
        id === null
          ? await api.POST("/api/v1/organizations/{id}/password-folders", {
              params: { path: { id: organization } },
              body: { name, parent_id: parent },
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

/**
 * A password's value, or with `version` the one a saved version kept. Each
 * call is audited; nothing is cached.
 */
export async function revealPassword(id: string, version?: number): Promise<string> {
  const { data, error, response } = await api.POST("/api/v1/passwords/{id}/reveal", {
    params: { path: { id }, query: version === undefined ? {} : { version_id: version } },
  });
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data.password;
}

/**
 * A password's current one-time code, or with `version` the code of the secret
 * a saved version kept. Each call is audited; nothing is cached.
 */
export async function oneTimeCode(id: string, version?: number): Promise<OneTimeCode> {
  const { data, error, response } = await api.POST("/api/v1/passwords/{id}/otp", {
    params: { path: { id }, query: version === undefined ? {} : { version_id: version } },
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

/** A password's saved versions, newest (the live one) first. */
export const revisionsQueryOptions = (password: string) =>
  queryOptions({
    queryKey: [...queryKeys.passwordRevisions, password],
    queryFn: async (): Promise<Revision[]> => {
      const { data, error, response } = await api.GET("/api/v1/passwords/{id}/revisions", {
        params: { path: { id: password } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** A password as one saved version, by its nine-digit id, saved it. */
export const revisionQueryOptions = (password: string, version: number) =>
  queryOptions({
    queryKey: [...queryKeys.passwordRevision, password, version],
    queryFn: async (): Promise<PasswordRevision> => {
      const { data, error, response } = await api.GET(
        "/api/v1/passwords/{id}/revisions/{version_id}",
        { params: { path: { id: password, version_id: version } } },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Makes a saved version the live one again. */
export function useRestoreRevision() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, version }: { id: string; version: number }): Promise<PasswordDetail> => {
      const { data, error, response } = await api.POST(
        "/api/v1/passwords/{id}/revisions/{version_id}/restore",
        { params: { path: { id, version_id: version } } },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** The largest attachment, as the server takes it: 512 MiB. */
export const MAX_ATTACHMENT_BYTES = 512 * 1024 * 1024;

/**
 * Whose attachments and related items: a password's id, or a document's as
 * `{ document: id }`.
 */
export type ItemOwner = string | { document: string };

const ownerKey = (owner: ItemOwner): string =>
  typeof owner === "string" ? owner : `document:${owner.document}`;

/** An item's attachments, oldest first. */
export const attachmentsQueryOptions = (owner: ItemOwner) =>
  queryOptions({
    queryKey: [...queryKeys.passwordAttachments, ownerKey(owner)],
    queryFn: async (): Promise<Attachment[]> => {
      const { data, error, response } =
        typeof owner === "string"
          ? await api.GET("/api/v1/passwords/{id}/attachments", {
              params: { path: { id: owner } },
            })
          : await api.GET("/api/v1/documents/{id}/attachments", {
              params: { path: { id: owner.document } },
            });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Attaches files to an item, one after another. */
export async function uploadAttachments(owner: ItemOwner, files: readonly File[]) {
  for (const file of files) {
    const upload = {
      // The file goes as it is, not as JSON.
      body: file as unknown as number[],
      bodySerializer: (body: unknown) => body as Blob,
      headers: { "Content-Type": file.type === "" ? "application/octet-stream" : file.type },
    };
    const { error, response } =
      typeof owner === "string"
        ? await api.POST("/api/v1/passwords/{id}/attachments", {
            params: { path: { id: owner }, query: { name: file.name } },
            ...upload,
          })
        : await api.POST("/api/v1/documents/{id}/attachments", {
            params: { path: { id: owner.document }, query: { name: file.name } },
            ...upload,
          });
    if (!response.ok) throw new ApiProblem(response.status, error);
  }
}

/** Attaches files to an item, one after another. */
export function useUploadAttachments(owner: ItemOwner) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (files: readonly File[]) => uploadAttachments(owner, files),
    onSettled: () =>
      queryClient.invalidateQueries({
        queryKey: [...queryKeys.passwordAttachments, ownerKey(owner)],
      }),
  });
}

export function useDeleteAttachment(owner: ItemOwner) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (id: string) => {
      const { error, response } = await api.DELETE("/api/v1/attachments/{id}", {
        params: { path: { id } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: () =>
      queryClient.invalidateQueries({
        queryKey: [...queryKeys.passwordAttachments, ownerKey(owner)],
      }),
  });
}

/** An item's related items, oldest link first. */
export const relatedQueryOptions = (owner: ItemOwner) =>
  queryOptions({
    queryKey: [...queryKeys.passwordRelated, ownerKey(owner)],
    queryFn: async (): Promise<RelatedItem[]> => {
      const { data, error, response } =
        typeof owner === "string"
          ? await api.GET("/api/v1/passwords/{id}/related-items", {
              params: { path: { id: owner } },
            })
          : await api.GET("/api/v1/documents/{id}/related-items", {
              params: { path: { id: owner.document } },
            });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Every item of an organization one may see: what related items are picked from. */
export const organizationItemsQueryOptions = (organization: string) =>
  queryOptions({
    queryKey: [...queryKeys.passwordRelated, "candidates", organization],
    queryFn: async (): Promise<OrganizationItem[]> => {
      const { data, error, response } = await api.GET("/api/v1/organizations/{id}/items", {
        params: { path: { id: organization } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Relates another item of the organization to an item; the link shows on both. */
export async function addRelated(owner: ItemOwner, other: { item_type: ItemKind; item_id: string }) {
  const { data, error, response } =
    typeof owner === "string"
      ? await api.POST("/api/v1/passwords/{id}/related-items", {
          params: { path: { id: owner } },
          body: other,
        })
      : await api.POST("/api/v1/documents/{id}/related-items", {
          params: { path: { id: owner.document } },
          body: other,
        });
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data;
}

/** Relates another item of the organization to this one; the link shows on both. */
export function useAddRelated(owner: ItemOwner) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (other: { item_type: ItemKind; item_id: string }) => addRelated(owner, other),
    onSettled: () => queryClient.invalidateQueries({ queryKey: queryKeys.passwordRelated }),
  });
}

export function useRemoveRelated() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (link: string) => {
      const { error, response } = await api.DELETE("/api/v1/related-items/{id}", {
        params: { path: { id: link } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: queryKeys.passwordRelated }),
  });
}

/** Moves folders into another folder, or with `null` to the top level. */
export function useMovePasswordFolders() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ ids, parent }: { ids: readonly string[]; parent: string | null }) => {
      for (const id of ids) {
        const { error, response } = await api.PATCH("/api/v1/password-folders/{id}", {
          params: { path: { id } },
          body: { parent_id: parent },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}
