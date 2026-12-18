// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Stack, Title } from "@mantine/core";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { UserForm } from "../../../../admin/UserForm";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/users/new")({
  staticData: { crumb: "New User" },
  component: NewUserPage,
});

function NewUserPage() {
  usePageTitle("New User");
  const navigate = useNavigate();
  return (
    <Stack gap="md">
      <Title order={1}>New User</Title>
      <UserForm
        user={null}
        onDone={() => {
          void navigate({ to: "/admin/users" });
        }}
      />
    </Stack>
  );
}
