// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useEffect } from "react";
import { displayName } from "../auth/displayName";
import type { User } from "../auth/session";
import { useDeleteUser } from "./users";

/** Asks before deleting `user`; closed while `user` is null. */
export function DeleteUserModal({
  user,
  onClose,
}: {
  user: User | null;
  onClose: () => void;
}) {
  const remove = useDeleteUser();
  const { reset } = remove;
  // A failure from an earlier attempt is not shown for the next user.
  useEffect(() => {
    reset();
  }, [user, reset]);

  return (
    <Modal
      opened={user !== null}
      onClose={onClose}
      title="Delete User"
      centered
    >
      {user !== null && (
        <Stack gap="md">
          {remove.isError && (
            <Alert
              color="red"
              variant="light"
              icon={<IconAlertCircle aria-hidden />}
            >
              {remove.error.message}
            </Alert>
          )}
          <Text size="sm">
            Delete <strong>{displayName(user)}</strong> ({user.email})? They are
            signed out at once and can no longer sign in.
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={remove.isPending}
              onClick={() => {
                remove.mutate(user.id, { onSuccess: onClose });
              }}
            >
              Delete User
            </Button>
          </Group>
        </Stack>
      )}
    </Modal>
  );
}
