// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Badge,
  Button,
  Group,
  Input,
  Modal,
  Stack,
  Switch,
  Text,
} from "@mantine/core";
import { IconAlertCircle, IconShieldOff } from "@tabler/icons-react";
import { useState } from "react";
import { displayName } from "../auth/displayName";
import type { User } from "../auth/session";
import { useResetUserMfa } from "./users";

interface Props {
  /** The user being edited, or `null` for a new one. */
  user: User | null;
  /** Their own account: nothing here can change. */
  isMe: boolean;
  /** An administrator, and you may not manage administrators. */
  blocked: boolean;
  /** The form's "require" switch. */
  required: {
    checked: boolean;
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
  };
}

/** In the user form: whether they use two-factor authentication, requiring it, and resetting it. */
export function UserMfaField({ user, isMe, blocked, required }: Props) {
  const [confirming, setConfirming] = useState(false);
  const enabled = user?.mfa_enabled ?? false;

  let note: string;
  if (user === null) {
    note = "";
  } else if (enabled) {
    note = "They sign in with their password and an authenticator app.";
  } else {
    note = "They sign in with their password alone.";
  }

  return (
    <Input.Wrapper label="Two-Factor Authentication">
      <Stack gap="sm" mt="xs">
        {user !== null && (
          <Group justify="space-between" wrap="nowrap" gap="sm">
            <Group gap="sm" wrap="nowrap">
              <Badge color={enabled ? "teal" : "gray"} variant="light">
                {enabled ? "On" : "Off"}
              </Badge>
              <Text size="sm" c="dimmed">
                {note}
              </Text>
            </Group>
            {enabled && !isMe && !blocked && (
              <Button
                size="xs"
                color="red.8"
                variant="outline"
                leftSection={<IconShieldOff size="1rem" aria-hidden />}
                onClick={() => {
                  setConfirming(true);
                }}
              >
                Reset MFA
              </Button>
            )}
          </Group>
        )}
        <Switch
          label="Require two-factor authentication"
          description={
            isMe
              ? "You cannot require it of yourself here; turn it on from your own account."
              : "Even when the instance does not require it of everyone. Without it, they set it up the next time they sign in."
          }
          disabled={isMe || blocked}
          checked={required.checked}
          onChange={required.onChange}
        />
      </Stack>
      {user !== null && (
        <ResetMfaModal
          user={confirming ? user : null}
          onClose={() => {
            setConfirming(false);
          }}
        />
      )}
    </Input.Wrapper>
  );
}

function ResetMfaModal({
  user,
  onClose,
}: {
  user: User | null;
  onClose: () => void;
}) {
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
            <Alert
              color="red"
              variant="light"
              icon={<IconAlertCircle aria-hidden />}
            >
              {reset.error.message}
            </Alert>
          )}
          <Text size="sm">
            Reset two-factor authentication for{" "}
            <strong>{displayName(user)}</strong> ({user.email})? Their
            authenticator app and recovery codes stop working and they are
            signed out everywhere. If it is required of them, they set it up
            again the next time they sign in.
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
