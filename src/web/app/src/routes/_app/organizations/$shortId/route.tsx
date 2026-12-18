// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Badge, Center, Group, Loader, Stack, Title } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, Outlet, useMatches } from "@tanstack/react-router";
import { ApiProblem } from "../../../../api/problem";
import { usePageTitle } from "../../../../components/usePageTitle";
import { OrganizationAvatar } from "../../../../organizations/OrganizationAvatar";
import {
  OrganizationCrumb,
  useCurrentOrganization,
} from "../../../../organizations/OrganizationPage";

// One organization: its name on top, its pages below, with the organization
// sidebar. Opening any of them counts as opening the organization.
export const Route = createFileRoute("/_app/organizations/$shortId")({
  staticData: { sidebar: "organization", crumb: OrganizationCrumb },
  component: OrganizationLayout,
});

function OrganizationLayout() {
  const organization = useCurrentOrganization();
  const header = useMatches({
    select: (matches) => !matches.some((m) => m.staticData.organizationHeader === false),
  });
  const error = organization.error;
  const missing = error instanceof ApiProblem && (error.status === 404 || error.status === 403);

  if (organization.data === undefined) {
    return (
      <>
        {error === null ? (
          <Center py="xl">
            <Loader size="sm" aria-label="Loading organization" />
          </Center>
        ) : (
          <Unavailable missing={missing} message={error.message} />
        )}
      </>
    );
  }
  const org = organization.data;
  if (!header) return <Outlet />;
  return (
    <Stack gap="lg">
      <Group gap="md" wrap="nowrap">
        <OrganizationAvatar name={org.name} logoUrl={org.logo_url} size="2.5rem" />
        <Title order={1}>{org.name}</Title>
        {org.archived_at !== null && (
          <Badge color="gray" variant="light">
            Archived
          </Badge>
        )}
      </Group>
      <Outlet />
    </Stack>
  );
}

function Unavailable({ missing, message }: { missing: boolean; message: string }) {
  usePageTitle("Organization");
  return missing ? (
    <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
      There is no such organization, or you cannot access it.
    </Alert>
  ) : (
    <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
      The organization could not be loaded. {message}
    </Alert>
  );
}
