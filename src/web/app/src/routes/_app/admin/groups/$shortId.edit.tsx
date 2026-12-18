// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { GroupForm } from "../../../../admin/GroupForm";
import { useGroupData } from "../../../../admin/useGroupData";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/groups/$shortId/edit")({
  staticData: { crumb: "Edit Group" },
  component: EditGroupPage,
});

function EditGroupPage() {
  usePageTitle("Edit Group");
  const navigate = useNavigate();
  const data = useGroupData();
  const { shortId } = Route.useParams();
  const group = data.data?.groups.find((g) => String(g.short_id) === shortId);
  const done = () => {
    void navigate({ to: "/admin/groups" });
  };

  return (
    <Stack gap="md">
      <Title order={1}>Edit Group</Title>
      {data.isPending && data.error === null && (
        <Center py="xl" maw="40rem">
          <Loader size="sm" aria-label="Loading" />
        </Center>
      )}
      {data.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The group could not be loaded. {data.error.message}
        </Alert>
      )}
      {data.data !== undefined && group === undefined && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          There is no such group. It may have been deleted.
        </Alert>
      )}
      {data.data !== undefined && group !== undefined && (
        <GroupForm
          group={group}
          users={data.data.users}
          organizations={data.data.organizations}
          onDone={done}
        />
      )}
    </Stack>
  );
}
