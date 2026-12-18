// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Center, Group, Loader, Stack, Title } from "@mantine/core";
import { IconAlertCircle, IconPlus } from "@tabler/icons-react";
import { createFileRoute, Link } from "@tanstack/react-router";
import { useState } from "react";
import { DeleteUserModal } from "../../../../admin/DeleteUserModal";
import { UsersTable } from "../../../../admin/UsersTable";
import { useUserData } from "../../../../admin/useUserData";
import type { User } from "../../../../auth/session";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/users/")({
  component: UsersPage,
});

function UsersPage() {
  usePageTitle("Users");
  const data = useUserData();
  const [deleting, setDeleting] = useState<User | null>(null);

  return (
    <Stack gap="md">
      <Group justify="space-between" wrap="nowrap">
        <Title order={1}>Users</Title>
        <Button component={Link} to="/admin/users/new" leftSection={<IconPlus aria-hidden size="1rem" />}>
          New
        </Button>
      </Group>
      {data.isPending && data.error === null && (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading users" />
        </Center>
      )}
      {data.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          The users could not be loaded. {data.error.message}
        </Alert>
      )}
      {data.data !== undefined && (
        <UsersTable
          users={data.data.users}
          roles={data.data.roles}
          groups={data.data.groups}
          organizations={data.data.organizations}
          onDelete={setDeleting}
        />
      )}
      <DeleteUserModal
        user={deleting}
        onClose={() => {
          setDeleting(null);
        }}
      />
    </Stack>
  );
}
