// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { queryOptions } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import type { CanvasNode } from "./nodes";

export type CanvasView = Schemas["CanvasView"];

export const canvasQueryOptions = (id: string) =>
  queryOptions({
    queryKey: [...queryKeys.canvases, id],
    queryFn: async (): Promise<CanvasView> => {
      const { data, error, response } = await api.GET(
        "/api/v1/documents/{id}/canvas",
        {
          params: { path: { id } },
        },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    // What is on screen is newer than the server's copy while editing.
    staleTime: Infinity,
  });

export async function saveCanvas(
  id: string,
  nodes: readonly CanvasNode[],
): Promise<CanvasView> {
  const { data, error, response } = await api.PUT(
    "/api/v1/documents/{id}/canvas",
    {
      params: { path: { id } },
      body: { nodes: [...nodes] },
    },
  );
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data;
}

export type Attachment = Schemas["AttachmentView"];

/** Attaches a picture to the canvas, for a media node to show. */
export async function uploadPicture(
  documentId: string,
  file: File,
): Promise<Attachment> {
  const { data, error, response } = await api.POST(
    "/api/v1/documents/{id}/attachments",
    {
      params: {
        path: { id: documentId },
        query: { name: file.name === "" ? "image.png" : file.name },
      },
      // The file goes as it is, not as JSON.
      body: file as unknown as number[],
      bodySerializer: (body: unknown) => body as Blob,
      headers: {
        "Content-Type":
          file.type === "" ? "application/octet-stream" : file.type,
      },
    },
  );
  if (data === undefined) throw new ApiProblem(response.status, error);
  return data;
}

/** Where a media node's picture is fetched from. */
export const pictureUrl = (attachment: string) =>
  `/api/v1/attachments/${attachment}/download`;
