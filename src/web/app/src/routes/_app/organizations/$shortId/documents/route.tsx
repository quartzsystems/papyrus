// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useQuery } from "@tanstack/react-query";
import { createFileRoute, Outlet, useParams, useSearch } from "@tanstack/react-router";
import { documentListQueryOptions } from "../../../../../documents/queries";
import { folderPath } from "../../../../../folders/tree";
import type { TrailCrumb } from "../../../../../layout/Breadcrumbs";

/** The folder the list shows and those above it, after "Documents" in the breadcrumb bar. */
function useFolderCrumb(): TrailCrumb[] {
  const { shortId } = useParams({ strict: false });
  const { folder: id }: { folder?: string } = useSearch({ strict: false });
  const list = useQuery({ ...documentListQueryOptions(shortId ?? ""), enabled: id !== undefined });
  if (id === undefined) return [];
  return folderPath(list.data?.folders ?? [], id).map((f) => ({
    label: f.name,
    search: { folder: f.id },
  }));
}

// An organization's documents: their own headings, without the organization's.
// The list adds the folder it shows to the breadcrumbs; a document's page
// names the document instead.
export const Route = createFileRoute("/_app/organizations/$shortId/documents")({
  staticData: { crumb: "Documents", organizationHeader: false, useCrumbTrail: useFolderCrumb },
  component: Outlet,
});
