// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type DocumentView = Schemas["DocumentView"];
export type DocumentList = Schemas["DocumentList"];
export type DocumentFolder = Schemas["DocumentFolderView"];
export type DocumentKind = Schemas["DocumentKind"];

/** Every document and folder of the organization with this short id. */
export const documentListQueryOptions = (organization: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentLists, organization],
    queryFn: async (): Promise<DocumentList> => {
      const { data, error, response } = await api.GET("/api/v1/organizations/{id}/documents", {
        params: { path: { id: organization } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** One document by short id. */
export const documentQueryOptions = (shortId: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentDetails, shortId],
    queryFn: async (): Promise<DocumentView> => {
      const { data, error, response } = await api.GET("/api/v1/documents/{id}", {
        params: { path: { id: shortId } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Reloads the documents, and the organization for its sidebar count. */
function useRefresh() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.documents }),
      queryClient.invalidateQueries({ queryKey: queryKeys.organizationDetails }),
    ]);
}

/** Archives (or with `restore`, restores) documents one after another. */
export function useSetDocumentsArchived() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ ids, restore }: { ids: readonly string[]; restore?: boolean }) => {
      for (const id of ids) {
        const params = { params: { path: { id } } };
        const { error, response } = restore
          ? await api.POST("/api/v1/documents/{id}/restore", params)
          : await api.POST("/api/v1/documents/{id}/archive", params);
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

/** Moves documents into a folder, or with `null` out of their folder. */
export function useMoveDocuments() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ ids, folder }: { ids: readonly string[]; folder: string | null }) => {
      for (const id of ids) {
        const { error, response } = await api.PATCH("/api/v1/documents/{id}", {
          params: { path: { id } },
          body: { folder_id: folder },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

/** Creates (`id` null) or renames a folder of documents. */
export function useSaveDocumentFolder(organization: string) {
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
    }): Promise<DocumentFolder> => {
      const { data, error, response } =
        id === null
          ? await api.POST("/api/v1/organizations/{id}/document-folders", {
              params: { path: { id: organization } },
              body: { name, parent_id: parent },
            })
          : await api.PATCH("/api/v1/document-folders/{id}", {
              params: { path: { id } },
              body: { name },
            });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** Deletes folders of documents; their documents move to the top level. */
export function useDeleteDocumentFolders() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (ids: readonly string[]) => {
      for (const id of ids) {
        const { error, response } = await api.DELETE("/api/v1/document-folders/{id}", {
          params: { path: { id } },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

/** Moves folders into another folder, or with `null` to the top level. */
export function useMoveDocumentFolders() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ ids, parent }: { ids: readonly string[]; parent: string | null }) => {
      for (const id of ids) {
        const { error, response } = await api.PATCH("/api/v1/document-folders/{id}", {
          params: { path: { id } },
          body: { parent_id: parent },
        });
        if (!response.ok) throw new ApiProblem(response.status, error);
      }
    },
    onSettled: refresh,
  });
}

/** Adds a document, or with `kind` a canvas, to the organization with this short id. */
export function useCreateDocument(organization: string) {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (body: {
      name: string;
      kind?: DocumentKind;
      folder_id?: string | null;
    }): Promise<DocumentView> => {
      const { data, error, response } = await api.POST("/api/v1/organizations/{id}/documents", {
        params: { path: { id: organization } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

export function useRenameDocument() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, name }: { id: string; name: string }): Promise<DocumentView> => {
      const { data, error, response } = await api.PATCH("/api/v1/documents/{id}", {
        params: { path: { id } },
        body: { name },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** Uploads a PDF or text file as a document, into `folder`. */
export function useUploadDocument(organization: string) {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({
      file,
      folder,
    }: {
      file: File;
      folder: string | null;
    }): Promise<DocumentView> => {
      const { data, error, response } = await api.POST(
        "/api/v1/organizations/{id}/documents/upload",
        {
          params: {
            path: { id: organization },
            query: folder === null ? { name: file.name } : { name: file.name, folder_id: folder },
          },
          // The file goes as it is, not as JSON.
          body: file as unknown as number[],
          bodySerializer: (body: unknown) => body as Blob,
          headers: { "Content-Type": "application/octet-stream" },
        },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: refresh,
  });
}

/** What a file document holds. It never changes, so it is not fetched again while kept. */
export const documentFileQueryOptions = (document: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentFiles, document],
    queryFn: async (): Promise<ArrayBuffer> => {
      const { data, error, response } = await api.GET("/api/v1/documents/{id}/file", {
        params: { path: { id: document } },
        parseAs: "arrayBuffer",
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    staleTime: Infinity,
    gcTime: 60_000,
  });

export type DocumentContent = Schemas["DocumentContentView"];
export type DocumentRevision = Schemas["DocumentRevisionView"];
export type DocumentRevisionContent = Schemas["DocumentRevisionContent"];
export type DocumentAccess = Schemas["DocumentAccessView"];
export type EmbeddedPassword = Schemas["EmbeddedPasswordView"];
export type UpdateDocument = Schemas["UpdateDocument"];

/** A written document's text, and its draft for those who may edit it. */
export const documentContentQueryOptions = (id: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentContent, id],
    queryFn: async (): Promise<DocumentContent> => {
      const { data, error, response } = await api.GET("/api/v1/documents/{id}/content", {
        params: { path: { id } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Keeps the draft being edited; the server cleans its HTML. */
export async function saveDraft(id: string, content: string): Promise<DocumentContent> {
  const { data, error, response } = await api.PUT("/api/v1/documents/{id}/draft", {
    params: { path: { id } },
    body: { content },
  });
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data;
}

/** Writes a fresh text into the cache, and the document's draft flag with it. */
function useStoreContent(id: string) {
  const queryClient = useQueryClient();
  return (content: DocumentContent) => {
    queryClient.setQueryData([...queryKeys.documentContent, id], content);
    return Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.documentDetails }),
      queryClient.invalidateQueries({ queryKey: queryKeys.documentLists }),
    ]);
  };
}

export function useSaveDraft(id: string) {
  const store = useStoreContent(id);
  return useMutation({
    mutationFn: (content: string) => saveDraft(id, content),
    onSuccess: store,
  });
}

export function usePublishDocument(id: string) {
  const store = useStoreContent(id);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (): Promise<DocumentContent> => {
      const { data, error, response } = await api.POST("/api/v1/documents/{id}/publish", {
        params: { path: { id } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: async (content) => {
      await Promise.all([
        store(content),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.documentRevisions, id] }),
      ]);
    },
  });
}

export function useDiscardDraft(id: string) {
  const store = useStoreContent(id);
  return useMutation({
    mutationFn: async (): Promise<DocumentContent> => {
      const { data, error, response } = await api.DELETE("/api/v1/documents/{id}/draft", {
        params: { path: { id } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: store,
  });
}

/** A document's revisions, newest first. */
export const documentRevisionsQueryOptions = (id: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentRevisions, id],
    queryFn: async (): Promise<DocumentRevision[]> => {
      const { data, error, response } = await api.GET("/api/v1/documents/{id}/revisions", {
        params: { path: { id } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

export const documentRevisionQueryOptions = (id: string, version: number) =>
  queryOptions({
    queryKey: [...queryKeys.documentRevisions, id, version],
    queryFn: async (): Promise<DocumentRevisionContent> => {
      const { data, error, response } = await api.GET(
        "/api/v1/documents/{id}/revisions/{version}",
        { params: { path: { id, version } } },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Puts a revision's text into the draft, to publish again. */
export function useRestoreDocumentRevision(id: string) {
  const store = useStoreContent(id);
  return useMutation({
    mutationFn: async (version: number): Promise<DocumentContent> => {
      const { data, error, response } = await api.POST(
        "/api/v1/documents/{id}/revisions/{version}/restore",
        { params: { path: { id, version } } },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: store,
  });
}

/** Who may see a document. */
export const documentAccessQueryOptions = (id: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentAccess, id],
    queryFn: async (): Promise<DocumentAccess> => {
      const { data, error, response } = await api.GET("/api/v1/documents/{id}/access", {
        params: { path: { id } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

/** Changes a document: its name, status, folder or access. */
export function useUpdateDocument(id: string) {
  const refresh = useRefresh();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: UpdateDocument): Promise<DocumentView> => {
      const { data, error, response } = await api.PATCH("/api/v1/documents/{id}", {
        params: { path: { id } },
        body,
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: async () => {
      await Promise.all([
        refresh(),
        queryClient.invalidateQueries({ queryKey: [...queryKeys.documentAccess, id] }),
      ]);
    },
  });
}

/** The passwords a document shows that one may see. */
export const documentPasswordsQueryOptions = (id: string) =>
  queryOptions({
    queryKey: [...queryKeys.documentPasswords, id],
    queryFn: async (): Promise<EmbeddedPassword[]> => {
      const { data, error, response } = await api.GET("/api/v1/documents/{id}/passwords", {
        params: { path: { id } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });

export function useEmbedPassword(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (password: string): Promise<EmbeddedPassword> => {
      const { data, error, response } = await api.POST("/api/v1/documents/{id}/passwords", {
        params: { path: { id } },
        body: { password_id: password },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSettled: () =>
      queryClient.invalidateQueries({ queryKey: [...queryKeys.documentPasswords, id] }),
  });
}

export function useRemoveEmbeddedPassword(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (password: string) => {
      const { error, response } = await api.DELETE(
        "/api/v1/documents/{id}/passwords/{password_id}",
        { params: { path: { id, password_id: password } } },
      );
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSettled: () =>
      queryClient.invalidateQueries({ queryKey: [...queryKeys.documentPasswords, id] }),
  });
}
