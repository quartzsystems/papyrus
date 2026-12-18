// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useAllOrganizations, useCan } from "../../../auth/guards";
import { NotAuthorizedPage } from "../../../components/NotAuthorizedPage";
import { usePageTitle } from "../../../components/usePageTitle";
import { OrganizationForm } from "../../../organizations/OrganizationForm";
import { statusesQueryOptions, typesQueryOptions } from "../../../organizations/queries";

export const Route = createFileRoute("/_app/organizations/new")({
  staticData: { crumb: "New Organization" },
  component: NewOrganizationPage,
});

function NewOrganizationPage() {
  usePageTitle("New Organization");
  // Creating needs access to every organization, the new one included.
  const mayCreate = useCan("organizations.create");
  const hasAll = useAllOrganizations();
  const allowed = mayCreate && hasAll;
  const navigate = useNavigate();
  const types = useQuery({ ...typesQueryOptions, enabled: allowed });
  const statuses = useQuery({ ...statusesQueryOptions, enabled: allowed });
  if (!allowed) return <NotAuthorizedPage />;
  const error = types.error ?? statuses.error;

  return (
    <Stack gap="md">
      <Title order={1}>New Organization</Title>
      {error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The form could not be loaded. {error.message}
        </Alert>
      )}
      {error === null && (types.data === undefined || statuses.data === undefined) && (
        <Center py="xl" maw="40rem">
          <Loader size="sm" aria-label="Loading" />
        </Center>
      )}
      {types.data !== undefined && statuses.data !== undefined && (
        <OrganizationForm
          organization={null}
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
