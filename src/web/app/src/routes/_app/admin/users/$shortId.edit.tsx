// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { UserForm } from "../../../../admin/UserForm";
import { usersQueryOptions } from "../../../../admin/users";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/users/$shortId/edit")({
  staticData: { crumb: "Edit User" },
  component: EditUserPage,
});

function EditUserPage() {
  usePageTitle("Edit User");
  const { shortId } = Route.useParams();
  const navigate = useNavigate();
  // The list is usually cached already, from the page this was opened on.
  const users = useQuery(usersQueryOptions);
  const user = users.data?.find((u) => String(u.short_id) === shortId);

  return (
    <Stack gap="md">
      <Title order={1}>Edit User</Title>
      {users.isPending && (
        <Center py="xl" maw="40rem">
          <Loader size="sm" aria-label="Loading user" />
        </Center>
      )}
      {users.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The user could not be loaded. {users.error.message}
        </Alert>
      )}
      {users.isSuccess && user === undefined && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          There is no such user. They may have been deleted.
        </Alert>
      )}
      {user !== undefined && (
        <UserForm
          user={user}
          onDone={() => {
            void navigate({ to: "/admin/users" });
          }}
        />
      )}
    </Stack>
  );
}
