// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useEffect } from "react";
import { useDeleteGroup, type Group as UserGroup } from "./groupsQueries";

/** Asks before deleting `group`; closed while `group` is null. */
export function DeleteGroupModal({
  group,
  onClose,
}: {
  group: UserGroup | null;
  onClose: () => void;
}) {
  const remove = useDeleteGroup();
  const { reset } = remove;
  useEffect(() => {
    reset();
  }, [group, reset]);

  return (
    <Modal
      opened={group !== null}
      onClose={onClose}
      title="Delete Group"
      centered
    >
      {group !== null && (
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
            Delete the group <strong>{group.name}</strong>? Its members lose the
            organizations it gave them; their own accounts stay.
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={remove.isPending}
              onClick={() => {
                remove.mutate(group.id, { onSuccess: onClose });
              }}
            >
              Delete Group
            </Button>
          </Group>
        </Stack>
      )}
    </Modal>
  );
}
