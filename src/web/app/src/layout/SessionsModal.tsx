// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Badge, Button, Center, Group, Loader, Modal, Paper, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { mySessionsQueryOptions, useRevokeSession, type MySession } from "../auth/sessions";

const DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

/** From the user menu: where the user is signed in, and ending the others. */
export function SessionsModal({ opened, onClose }: { opened: boolean; onClose: () => void }) {
  const sessions = useQuery({ ...mySessionsQueryOptions, enabled: opened });
  const revoke = useRevokeSession();
  return (
    <Modal opened={opened} onClose={onClose} title="Sessions" size="lg" centered>
      <Stack gap="md">
        <Text size="sm" c="dimmed">
          Where you are signed in. A session ends after a while without activity, and 12 hours
          after signing in.
        </Text>
        {revoke.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {revoke.error.message}
          </Alert>
        )}
        {sessions.isPending ? (
          <Center py="md">
            <Loader size="sm" />
          </Center>
        ) : sessions.isError ? (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            Could not load your sessions. Try again.
          </Alert>
        ) : (
          <Stack gap="sm" component="ul" role="list" aria-label="Your sessions" p={0} m={0}>
            {sessions.data.map((s) => (
              <SessionItem
                key={s.id}
                session={s}
                ending={revoke.isPending && revoke.variables === s.id}
                onEnd={() => {
                  revoke.mutate(s.id);
                }}
              />
            ))}
          </Stack>
        )}
      </Stack>
    </Modal>
  );
}

function SessionItem({
  session,
  ending,
  onEnd,
}: {
  session: MySession;
  ending: boolean;
  onEnd: () => void;
}) {
  const where = session.ip ?? "Unknown address";
  return (
    <Paper component="li" withBorder p="sm" aria-label={session.current ? `${where}, this session` : where}>
      <Group justify="space-between" wrap="nowrap" gap="sm">
        <Stack gap={2} miw={0}>
          <Group gap="xs">
            <Text size="sm" fw={500}>
              {where}
            </Text>
            {session.current && (
              <Badge size="sm" variant="light">
                This session
              </Badge>
            )}
          </Group>
          <Text size="xs" c="dimmed" truncate="end">
            {session.user_agent ?? "Unknown browser"}
          </Text>
          <Text size="xs" c="dimmed">
            Signed in {DATE.format(new Date(session.created_at))} · last active{" "}
            {DATE.format(new Date(session.last_seen_at))}
          </Text>
        </Stack>
        {!session.current && (
          <Button size="xs" variant="outline" color="red" loading={ending} onClick={onEnd}>
            Sign Out
          </Button>
        )}
      </Group>
    </Paper>
  );
}
