// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Badge, Button, Group, Modal, Paper, Stack, Text, Title } from "@mantine/core";
import { IconAlertCircle, IconShieldOff } from "@tabler/icons-react";
import { useState } from "react";
import { displayName } from "../auth/displayName";
import { useCan, useCurrentUser } from "../auth/guards";
import type { User } from "../auth/session";
import { useResetUserMfa } from "./users";

/** On the user edit page: whether they use MFA, and resetting it. */
export function UserMfaSection({ user }: { user: User }) {
  const me = useCurrentUser();
  const canManageAdmins = useCan("administrators.manage");
  const [confirming, setConfirming] = useState(false);
  const isMe = user.id === me.id;
  const blocked = user.role === "admin" && !canManageAdmins;

  let note: string;
  if (isMe) {
    note = "This is your own account; you cannot reset it here.";
  } else if (blocked) {
    note = "Only administrators who manage administrators can reset an administrator.";
  } else if (user.mfa_enabled) {
    note =
      "Resetting turns it off and signs them out everywhere, for someone who lost their authenticator app and recovery codes.";
  } else {
    note = "They sign in with their password alone.";
  }

  return (
    <Paper withBorder p="md" maw="40rem">
      <Stack gap="sm">
        <Group justify="space-between" wrap="nowrap">
          <Title order={2} size="h4">
            Two-Factor Authentication
          </Title>
          {user.mfa_enabled ? (
            <Badge color="teal" variant="light">
              On
            </Badge>
          ) : (
            <Badge color="gray" variant="light">
              Off
            </Badge>
          )}
        </Group>
        <Text size="sm" c="dimmed">
          {note}
        </Text>
        {user.mfa_enabled && !isMe && !blocked && (
          <Group justify="flex-end">
            <Button
              color="red.8"
              variant="outline"
              leftSection={<IconShieldOff size="1rem" aria-hidden />}
              onClick={() => {
                setConfirming(true);
              }}
            >
              Reset MFA
            </Button>
          </Group>
        )}
      </Stack>
      <ResetMfaModal
        user={confirming ? user : null}
        onClose={() => {
          setConfirming(false);
        }}
      />
    </Paper>
  );
}

function ResetMfaModal({ user, onClose }: { user: User | null; onClose: () => void }) {
  const reset = useResetUserMfa();
  return (
    <Modal
      opened={user !== null}
      onClose={() => {
        reset.reset();
        onClose();
      }}
      title="Reset Two-Factor Authentication"
      centered
    >
      {user !== null && (
        <Stack gap="md">
          {reset.isError && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {reset.error.message}
            </Alert>
          )}
          <Text size="sm">
            Reset two-factor authentication for <strong>{displayName(user)}</strong> ({user.email})?
            Their authenticator app and recovery codes stop working and they are signed out
            everywhere. If the instance requires two-factor authentication, they set it up again
            the next time they sign in.
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={reset.isPending}
              onClick={() => {
                reset.mutate(user.id, { onSuccess: onClose });
              }}
            >
              Reset MFA
            </Button>
          </Group>
        </Stack>
      )}
    </Modal>
  );
}
