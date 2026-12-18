// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, TextInput } from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { ApiProblem } from "../api/problem";
import { useSaveFolder, type Folder } from "./queries";

interface Props {
  /** The organization's short id. */
  organization: string;
  /** `null` while closed; "new" for a new folder; else the folder to rename. */
  folder: Folder | "new" | null;
  onClose: () => void;
}

/** New folder, or rename one. */
export function FolderModal({ organization, folder, onClose }: Props) {
  return (
    <Modal
      opened={folder !== null}
      onClose={onClose}
      title={folder === "new" ? "New Folder" : "Rename Folder"}
      centered
    >
      {folder !== null && (
        <FolderForm organization={organization} folder={folder === "new" ? null : folder} onClose={onClose} />
      )}
    </Modal>
  );
}

function FolderForm({
  organization,
  folder,
  onClose,
}: {
  organization: string;
  folder: Folder | null;
  onClose: () => void;
}) {
  const save = useSaveFolder(organization);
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
          { id: folder?.id ?? null, name: v.name.trim() },
          {
            onSuccess: onClose,
            onError: (e) => {
              if (e instanceof ApiProblem && e.code === "folder_name_taken") {
                form.setFieldError("name", "There is already a folder with this name.");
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
