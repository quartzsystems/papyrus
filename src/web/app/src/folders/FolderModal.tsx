// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, TextInput } from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import type { UseMutationResult } from "@tanstack/react-query";
import { ApiProblem } from "../api/problem";

/** What a folder list shows of a folder: passwords' and documents' alike. */
export interface FolderLike {
  id: string;
  name: string;
}

/** Creates (`id` null, inside `parent`) or renames a folder. */
export type SaveFolder = UseMutationResult<
  unknown,
  Error,
  { id: string | null; name: string; parent?: string | null }
>;

interface Props {
  /** `null` while closed; "new" for a new folder; else the folder to rename. */
  folder: FolderLike | "new" | null;
  /** Where a new folder goes: the folder being shown, or `null` for the top level. */
  parent?: string | null;
  save: SaveFolder;
  onClose: () => void;
}

/** New folder, or rename one. */
export function FolderModal({ folder, parent = null, save, onClose }: Props) {
  const close = () => {
    save.reset();
    onClose();
  };
  return (
    <Modal
      opened={folder !== null}
      onClose={close}
      title={folder === "new" ? "New Folder" : "Rename Folder"}
      centered
    >
      {folder !== null && (
        <FolderForm
          folder={folder === "new" ? null : folder}
          parent={parent}
          save={save}
          onClose={close}
        />
      )}
    </Modal>
  );
}

function FolderForm({
  folder,
  parent,
  save,
  onClose,
}: {
  folder: FolderLike | null;
  parent: string | null;
  save: SaveFolder;
  onClose: () => void;
}) {
  const form = useForm({
    mode: "controlled",
    initialValues: { name: folder?.name ?? "" },
    validate: { name: (v) => (v.trim() === "" ? "Enter a name." : null) },
  });
  const taken = save.error instanceof ApiProblem && save.error.code === "folder_name_taken";
  return (
    <form
      noValidate
      onSubmit={form.onSubmit((v) => {
        save.mutate(
          folder === null
            ? { id: null, name: v.name.trim(), parent }
            : { id: folder.id, name: v.name.trim() },
          {
            onSuccess: onClose,
            onError: (e) => {
              if (e instanceof ApiProblem && e.code === "folder_name_taken") {
                form.setFieldError("name", "There is already a folder with this name here.");
              }
            },
          },
        );
      })}
    >
      <Stack gap="md">
        {save.error !== null && !taken && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {save.error.message}
          </Alert>
        )}
        <TextInput label="Name" data-autofocus key={form.key("name")} {...form.getInputProps("name")} />
        <Group justify="flex-end" gap="sm">
          <Button variant="default" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" loading={save.isPending}>
            {folder === null ? "Create Folder" : "Save"}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
