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

export const Route = createFileRoute("/_app/admin/roles/new")({
  staticData: { crumb: "New Role" },
  component: NewRolePage,
});

function NewRolePage() {
  usePageTitle("New Role");
  const navigate = useNavigate();
  const roles = useQuery(rolesQueryOptions);
  return (
    <Stack gap="md">
      <Title order={1}>New Role</Title>
      {roles.isPending && (
        <Center py="xl" maw="40rem">
          <Loader size="sm" aria-label="Loading roles" />
        </Center>
      )}
      {roles.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The roles could not be loaded. {roles.error.message}
        </Alert>
      )}
      {roles.isSuccess && (
        <RoleForm
          role={null}
          builtIn={roles.data.built_in}
          onDone={() => {
            void navigate({ to: "/admin/roles" });
          }}
        />
      )}
    </Stack>
  );
}
