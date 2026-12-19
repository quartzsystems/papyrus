// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import type { UseMutationResult } from "@tanstack/react-query";
import type { FolderLike } from "./FolderModal";

interface Props {
  /** The folders to delete, with how many things (folders and items) each holds; `null` while closed. */
  folders: readonly { folder: FolderLike; count: number }[] | null;
  /** Deletes folders by id. */
  remove: UseMutationResult<unknown, Error, readonly string[]>;
  /** What the count counts, such as "item" and "items". */
  noun: { one: string; many: string };
  onClose: () => void;
  onDeleted: () => void;
}

/** Confirms deleting folders. What is in them is kept, one level up. */
export function DeleteFoldersModal({ folders, remove, noun, onClose, onDeleted }: Props) {
  const one = folders?.length === 1 ? folders[0] : undefined;
  const held = folders?.reduce((n, f) => n + f.count, 0) ?? 0;
  const items = held === 1 ? `1 ${noun.one}` : `${String(held)} ${noun.many}`;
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
              : `The ${items} in ${one === undefined ? "them" : "it"} move up one level; none are deleted.`}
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
