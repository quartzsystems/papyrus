// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Badge, Group, Loader, Text } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { adminPingQueryOptions } from "../../../auth/adminPing";
import { RequirePermission } from "../../../auth/guards";
import { PagePlaceholder } from "../../../components/PagePlaceholder";

export const Route = createFileRoute("/_app/admin/settings")({
  staticData: { crumb: "Settings" },
  component: SettingsPage,
});

function SettingsPage() {
  return (
    <RequirePermission permission="settings.manage">
      <PagePlaceholder title="Settings">
        <ServerCheck />
      </PagePlaceholder>
    </RequirePermission>
  );
}

/** Asks the server whether it agrees that this user is an administrator. */
function ServerCheck() {
  const ping = useQuery(adminPingQueryOptions);
  return (
    <Group gap="xs" mt="md">
      <Text size="sm">Server access check:</Text>
      {ping.isPending && <Loader size="xs" aria-label="Checking" />}
      {ping.data === true && (
        <Badge color="green" variant="light">
          Accepted
        </Badge>
      )}
      {ping.data === false && (
        <Badge color="red" variant="light">
          Refused
        </Badge>
      )}
      {ping.isError && (
        <Badge color="gray" variant="light">
          Could not check
        </Badge>
      )}
    </Group>
  );
}
