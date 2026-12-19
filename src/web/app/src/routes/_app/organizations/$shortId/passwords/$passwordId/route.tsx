// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader } from "@mantine/core";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, Outlet, useParams, useSearch } from "@tanstack/react-router";
import { ApiProblem } from "../../../../../../api/problem";
import { useCurrentOrganization } from "../../../../../../organizations/OrganizationPage";
import { PasswordSidebar } from "../../../../../../passwords/PasswordSidebar";
import { folderPath, folderSearch } from "../../../../../../folders/tree";
import type { TrailCrumb } from "../../../../../../layout/Breadcrumbs";
import {
  passwordListQueryOptions,
  passwordQueryOptions,
  type PasswordDetail,
} from "../../../../../../passwords/queries";

/** The password of the page being shown, from the address. */
export function useCurrentPassword(): UseQueryResult<PasswordDetail> {
  const { passwordId } = useParams({ strict: false });
  return useQuery(passwordQueryOptions(passwordId ?? ""));
}

function PasswordCrumb(): string {
  return useCurrentPassword().data?.name ?? "Password";
}

/** The folders the password is in, between "Passwords" and its name. */
function useFolderCrumbs(): TrailCrumb[] {
  const { shortId } = useParams({ strict: false });
  const folder = useCurrentPassword().data?.folder_id ?? null;
  const list = useQuery({
    ...passwordListQueryOptions(shortId ?? ""),
    enabled: folder !== null,
  });
  if (folder === null) return [];
  return folderPath(list.data?.folders ?? [], folder).map((f) => ({
    label: f.name,
    search: folderSearch(f),
  }));
}

// One password, by its nine-digit id: its page and its edit page, each with
// the password's sidebar on the right.
export const Route = createFileRoute("/_app/organizations/$shortId/passwords/$passwordId")({
  staticData: { crumb: PasswordCrumb, useCrumbParents: useFolderCrumbs },
  component: PasswordLayout,
});

function PasswordLayout() {
  const password = useCurrentPassword();
  const org = useCurrentOrganization().data;
  const { shortId } = Route.useParams();
  const search: { version_id?: number } = useSearch({ strict: false });
  const error = password.error;
  // A password of another organization is not found here either.
  const elsewhere =
    password.data !== undefined && org !== undefined && password.data.organization_id !== org.id;
  if (password.data === undefined || elsewhere) {
    if (error === null && !elsewhere) {
      return (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading password" />
        </Center>
      );
    }
    const missing = elsewhere || (error instanceof ApiProblem && error.status === 404);
    return (
      <Alert
        color={missing ? "yellow" : "red"}
        variant="light"
        icon={<IconAlertCircle aria-hidden />}
        maw="40rem"
      >
        {missing
          ? "There is no such password. It may be in another organization."
          : `The password could not be loaded. ${error?.message ?? ""}`}
      </Alert>
    );
  }
  return (
    <>
      <Outlet />
      <PasswordSidebar
        organization={shortId}
        organizationName={org?.name ?? "this organization"}
        password={password.data}
        version={search.version_id}
      />
    </>
  );
}
