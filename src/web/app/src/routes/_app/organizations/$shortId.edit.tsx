// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { ApiProblem } from "../../../api/problem";
import { RequirePermission } from "../../../auth/guards";
import { usePageTitle } from "../../../components/usePageTitle";
import { OrganizationForm } from "../../../organizations/OrganizationForm";
import {
  organizationQueryOptions,
  statusesQueryOptions,
  typesQueryOptions,
} from "../../../organizations/queries";

export const Route = createFileRoute("/_app/organizations/$shortId/edit")({
  staticData: { crumb: "Edit Organization" },
  component: () => (
    <RequirePermission permission="organizations.edit">
      <EditOrganizationPage />
    </RequirePermission>
  ),
});

function EditOrganizationPage() {
  usePageTitle("Edit Organization");
  const navigate = useNavigate();
  const { shortId } = Route.useParams();
  const organization = useQuery(organizationQueryOptions(shortId));
  const types = useQuery(typesQueryOptions);
  const statuses = useQuery(statusesQueryOptions);
  const error = organization.error ?? types.error ?? statuses.error;
  const missing = error instanceof ApiProblem && (error.status === 404 || error.status === 403);
  const archived = organization.data !== undefined && organization.data.archived_at !== null;

  return (
    <Stack gap="md">
      <Title order={1}>Edit Organization</Title>
      {missing && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          There is no such organization, or you cannot access it.
        </Alert>
      )}
      {error !== null && !missing && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The organization could not be loaded. {error.message}
        </Alert>
      )}
      {archived && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          This organization is archived and can no longer be changed.
        </Alert>
      )}
      {error === null &&
        (organization.data === undefined || types.data === undefined || statuses.data === undefined) && (
          <Center py="xl" maw="40rem">
            <Loader size="sm" aria-label="Loading" />
          </Center>
        )}
      {organization.data !== undefined &&
        !archived &&
        types.data !== undefined &&
        statuses.data !== undefined && (
          <OrganizationForm
            organization={organization.data}
            types={types.data}
            statuses={statuses.data}
            onDone={() => {
              void navigate({ to: "/organizations" });
            }}
          />
        )}
    </Stack>
  );
}
