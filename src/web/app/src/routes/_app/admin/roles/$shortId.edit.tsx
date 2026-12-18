// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { RoleForm } from "../../../../admin/RoleForm";
import { rolesQueryOptions } from "../../../../admin/rolesQueries";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/roles/$shortId/edit")({
  staticData: { crumb: "Edit Role" },
  component: EditRolePage,
});

function EditRolePage() {
  usePageTitle("Edit Role");
  const { shortId } = Route.useParams();
  const navigate = useNavigate();
  const roles = useQuery(rolesQueryOptions);
  const role = roles.data?.custom.find((r) => String(r.short_id) === shortId);

  return (
    <Stack gap="md">
      <Title order={1}>Edit Role</Title>
      {roles.isPending && (
        <Center py="xl" maw="40rem">
          <Loader size="sm" aria-label="Loading role" />
        </Center>
      )}
      {roles.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The role could not be loaded. {roles.error.message}
        </Alert>
      )}
      {roles.isSuccess && role === undefined && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          There is no such role. It may have been deleted.
        </Alert>
      )}
      {roles.isSuccess && role !== undefined && (
        <RoleForm
          role={role}
          builtIn={roles.data.built_in}
          onDone={() => {
            void navigate({ to: "/admin/roles" });
          }}
        />
      )}
    </Stack>
  );
}
