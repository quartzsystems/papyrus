// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Stack, Text, Title } from "@mantine/core";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import { useParams } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { usePageTitle } from "../components/usePageTitle";
import { organizationQueryOptions, type OrganizationDetail } from "./queries";

/**
 * The organization of the page being shown, from the address. Only for pages
 * below /organizations/$shortId. (Not `from` that route: the route's own
 * options use this, and the types would go round in a circle.)
 */
export function useCurrentOrganization(): UseQueryResult<OrganizationDetail> {
  const { shortId } = useParams({ strict: false });
  return useQuery(organizationQueryOptions(shortId ?? ""));
}

/** Sets the tab title to the organization's name and, below Home, the page's. */
export function useOrganizationPageTitle(page?: string): void {
  const name = useCurrentOrganization().data?.name ?? "Organization";
  usePageTitle(page === undefined ? name : `${page} · ${name}`);
}

/** The breadcrumb for an organization: its name. */
export function OrganizationCrumb(): string {
  return useCurrentOrganization().data?.name ?? "Organization";
}

/** One page of an organization, under the organization's own heading. */
export function OrganizationPage({ title, children }: { title: string; children: ReactNode }) {
  useOrganizationPageTitle(title);
  return (
    <Stack gap="md">
      <Title order={2} size="h3">
        {title}
      </Title>
      {children}
    </Stack>
  );
}

/** A page of an organization that is not built yet. */
export function OrganizationPlaceholder({ title }: { title: string }) {
  return (
    <OrganizationPage title={title}>
      <Text c="dimmed">This section is not built yet.</Text>
    </OrganizationPage>
  );
}
