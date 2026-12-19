// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useQuery } from "@tanstack/react-query";
import { createFileRoute, Outlet, useParams, useSearch } from "@tanstack/react-router";
import { folderByShortId, folderPath, folderSearch } from "../../../../../folders/tree";
import type { TrailCrumb } from "../../../../../layout/Breadcrumbs";
import { passwordListQueryOptions } from "../../../../../passwords/queries";

/** The folder the list shows and those above it, after "Passwords" in the breadcrumb bar. */
function useFolderCrumb(): TrailCrumb[] {
  const { shortId } = useParams({ strict: false });
  // The folder by its short id, as the address names it.
  const { folder: id }: { folder?: number } = useSearch({ strict: false });
  const list = useQuery({ ...passwordListQueryOptions(shortId ?? ""), enabled: id !== undefined });
  const folders = list.data?.folders ?? [];
  const folder = folderByShortId(folders, id);
  if (folder === undefined) return [];
  return folderPath(folders, folder.id).map((f) => ({ label: f.name, search: folderSearch(f) }));
}

// An organization's passwords: their own headings, without the organization's.
// The list adds the folder it shows to the breadcrumbs; a password's pages
// name the password instead.
export const Route = createFileRoute("/_app/organizations/$shortId/passwords")({
  staticData: { crumb: "Passwords", organizationHeader: false, useCrumbTrail: useFolderCrumb },
  component: Outlet,
});
