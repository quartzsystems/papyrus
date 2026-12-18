// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Center, Group, Loader, Stack, Text, Title } from "@mantine/core";
import { IconAlertCircle, IconPlus } from "@tabler/icons-react";
import { createFileRoute, Link } from "@tanstack/react-router";
import { useState } from "react";
import { DeleteGroupModal } from "../../../../admin/DeleteGroupModal";
import { GroupsTable } from "../../../../admin/GroupsTable";
import type { Group as UserGroup } from "../../../../admin/groupsQueries";
import { useGroupData } from "../../../../admin/useGroupData";
import { useCurrentUser } from "../../../../auth/guards";
import { usePageTitle } from "../../../../components/usePageTitle";

export const Route = createFileRoute("/_app/admin/groups/")({
  component: GroupsPage,
});

function GroupsPage() {
  usePageTitle("Groups");
  const me = useCurrentUser();
  const data = useGroupData();
  const [deleting, setDeleting] = useState<UserGroup | null>(null);
  // Mirrors the server: administrators change every group, others their own.
  const canChange = (group: UserGroup) => me.role === "admin" || group.member_ids.includes(me.id);

  return (
    <Stack gap="md">
      <Group justify="space-between" wrap="nowrap">
        <Title order={1}>Groups</Title>
        <Button
          component={Link}
          to="/admin/groups/new"
          leftSection={<IconPlus aria-hidden size="1rem" />}
        >
          New
        </Button>
      </Group>
      <Text size="sm" c="dimmed">
        Members of a group can access its organizations, on top of their own.
      </Text>
      {data.isPending && data.error === null && (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading groups" />
        </Center>
      )}
      {data.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          The groups could not be loaded. {data.error.message}
        </Alert>
      )}
      {data.data !== undefined &&
        (data.data.groups.length === 0 ? (
          <Text size="sm" c="dimmed">
            No groups yet.
          </Text>
        ) : (
          <GroupsTable
            groups={data.data.groups}
            users={data.data.users}
            organizations={data.data.organizations}
            canChange={canChange}
            onDelete={setDeleting}
          />
        ))}
      <DeleteGroupModal
        group={deleting}
        onClose={() => {
          setDeleting(null);
        }}
      />
    </Stack>
  );
}
