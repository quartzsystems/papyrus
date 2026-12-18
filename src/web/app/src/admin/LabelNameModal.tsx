// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, TextInput } from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { useEffect } from "react";
import { ApiProblem } from "../api/problem";
import {
  useCreateLabel,
  useRenameLabel,
  type LabelKind,
  type LabelSummary,
} from "../organizations/queries";
import type { LabelKindText } from "./labelKinds";

const MAX_CHARS = 50;

interface Props {
  kind: LabelKind;
  text: LabelKindText;
  /** Open to add one (`"new"`) or to rename one; closed while null. */
  editing: LabelSummary | "new" | null;
  onClose: () => void;
}

/** Adds a type or status, or renames one. */
export function LabelNameModal({ kind, text, editing, onClose }: Props) {
  const create = useCreateLabel(kind);
  const rename = useRenameLabel(kind);
  const save = editing === "new" ? create : rename;
  const form = useForm({
    initialValues: { name: "" },
    validate: {
      name: (v) =>
        v.trim() === ""
          ? "Enter a name."
          : v.trim().length > MAX_CHARS
            ? `Use at most ${String(MAX_CHARS)} characters.`
            : null,
    },
  });
  const { setValues, resetDirty, clearErrors } = form;
  const { reset: resetCreate } = create;
  const { reset: resetRename } = rename;
  useEffect(() => {
    if (editing === null) return;
    setValues({ name: editing === "new" ? "" : editing.name });
    resetDirty();
    clearErrors();
    resetCreate();
    resetRename();
  }, [editing, setValues, resetDirty, clearErrors, resetCreate, resetRename]);

  const isTaken = (e: Error) => e instanceof ApiProblem && e.code === "name_taken";
  const onError = (e: Error) => {
    if (isTaken(e)) form.setFieldError("name", `There is already a ${text.noun} with this name.`);
  };
  const submit = form.onSubmit(({ name }) => {
    const trimmed = name.trim();
    if (editing === "new") {
      create.mutate(trimmed, { onSuccess: onClose, onError });
    } else if (editing !== null) {
      rename.mutate({ id: editing.id, name: trimmed }, { onSuccess: onClose, onError });
    }
  });
  // A taken name shows under the field; anything else above the form.
  const failure = save.error !== null && !isTaken(save.error) ? save.error : null;

  const title = editing === "new" ? `New ${text.singular}` : `Rename ${text.singular}`;
  return (
    <Modal opened={editing !== null} onClose={onClose} title={title} centered>
      <form onSubmit={submit} noValidate>
        <Stack gap="md">
          {failure !== null && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {failure.message}
            </Alert>
          )}
          <TextInput
            label="Name"
            withAsterisk
            data-autofocus
            maxLength={MAX_CHARS}
            key={form.key("name")}
            {...form.getInputProps("name")}
          />
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" loading={save.isPending}>
              {editing === "new" ? `Add ${text.singular}` : "Save"}
            </Button>
          </Group>
        </Stack>
      </form>
    </Modal>
  );
}
