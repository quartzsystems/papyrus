// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { UserForm } from "../../../../admin/UserForm";
import { UserMfaSection } from "../../../../admin/UserMfaSection";
import { useUserData } from "../../../../admin/useUserData";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/users/$shortId/edit")({
  staticData: { crumb: "Edit User" },
  component: EditUserPage,
});

function EditUserPage() {
  usePageTitle("Edit User");
  const navigate = useNavigate();
  const data = useUserData();
  const { shortId } = Route.useParams();
  const user = data.data?.users.find((u) => String(u.short_id) === shortId);
  const done = () => {
    void navigate({ to: "/admin/users" });
  };

  return (
    <Stack gap="md">
      <Title order={1}>Edit User</Title>
      {data.isPending && data.error === null && (
        <Center py="xl" maw="40rem">
          <Loader size="sm" aria-label="Loading" />
        </Center>
      )}
      {data.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The user could not be loaded. {data.error.message}
        </Alert>
      )}
      {data.data !== undefined && user === undefined && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          There is no such user. They may have been deleted.
        </Alert>
      )}
      {data.data !== undefined && user !== undefined && (
        <>
          <UserForm
            user={user}
            roles={data.data.roles}
            groups={data.data.groups}
            organizations={data.data.organizations}
            onDone={done}
          />
          <UserMfaSection user={user} />
        </>
      )}
    </Stack>
  );
}
