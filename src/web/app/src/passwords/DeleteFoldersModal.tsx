// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useDeleteFolders, type Folder } from "./queries";

interface Props {
  /** The folders to delete, with how many passwords each holds; `null` while closed. */
  folders: readonly { folder: Folder; count: number }[] | null;
  onClose: () => void;
  onDeleted: () => void;
}

const passwords = (n: number) => (n === 1 ? "1 password" : `${String(n)} passwords`);

/** Confirms deleting folders. Their passwords are kept. */
export function DeleteFoldersModal({ folders, onClose, onDeleted }: Props) {
  const remove = useDeleteFolders();
  const one = folders?.length === 1 ? folders[0] : undefined;
  const held = folders?.reduce((n, f) => n + f.count, 0) ?? 0;
  return (
    <Modal
      opened={folders !== null}
      onClose={() => {
        remove.reset();
        onClose();
      }}
      title={one === undefined ? "Delete Folders" : "Delete Folder"}
      centered
    >
      {folders !== null && (
        <Stack gap="md">
          {remove.isError && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {remove.error.message}
            </Alert>
          )}
          <Text size="sm">
            {one === undefined ? (
              <>Delete {folders.length} folders?</>
            ) : (
              <>
                Delete the folder <strong>{one.folder.name}</strong>?
              </>
            )}{" "}
            {held === 0
              ? "Nothing is in them."
              : `The ${passwords(held)} in ${one === undefined ? "them" : "it"} move to the top level; none are deleted.`}
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={remove.isPending}
              onClick={() => {
                remove.mutate(
                  folders.map((f) => f.folder.id),
                  { onSuccess: onDeleted },
                );
              }}
            >
              Delete
            </Button>
          </Group>
        </Stack>
      )}
    </Modal>
  );
}
