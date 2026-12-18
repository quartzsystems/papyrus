// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Center, Group, Loader, Stack, Text, Title } from "@mantine/core";
import { IconAlertCircle, IconPlus } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, Link } from "@tanstack/react-router";
import { useState } from "react";
import { DeleteRoleModal } from "../../../../admin/DeleteRoleModal";
import { BuiltInRolesTable, CustomRolesTable } from "../../../../admin/RolesTables";
import { rolesQueryOptions, type CustomRole } from "../../../../admin/rolesQueries";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/roles/")({
  component: RolesPage,
});

function RolesPage() {
  usePageTitle("Roles");
  const roles = useQuery(rolesQueryOptions);
  const [deleting, setDeleting] = useState<CustomRole | null>(null);

  return (
    <Stack gap="xl">
      <Group justify="space-between" wrap="nowrap">
        <Title order={1}>Roles</Title>
        <Button
          component={Link}
          to="/admin/roles/new"
          leftSection={<IconPlus aria-hidden size="1rem" />}
        >
          New
        </Button>
      </Group>
      {roles.isPending && (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading roles" />
        </Center>
      )}
      {roles.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          The roles could not be loaded. {roles.error.message}
        </Alert>
      )}
      {roles.isSuccess && (
        <>
          <Stack gap="xs">
            <Title order={2} size="h4">
              Built-in Roles
            </Title>
            <Text size="sm" c="dimmed">
              Every Papyrus has these. Open one to see what it allows.
            </Text>
            <BuiltInRolesTable roles={roles.data.built_in} />
          </Stack>
          <Stack gap="xs">
            <Title order={2} size="h4">
              Custom Roles
            </Title>
            <CustomRolesTable roles={roles.data.custom} onDelete={setDeleting} />
          </Stack>
        </>
      )}
      <DeleteRoleModal
        role={deleting}
        onClose={() => {
          setDeleting(null);
        }}
      />
    </Stack>
  );
}
