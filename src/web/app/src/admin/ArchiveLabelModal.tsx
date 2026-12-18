// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useEffect } from "react";
import { useArchiveLabel, type LabelKind, type LabelSummary } from "../organizations/queries";
import type { LabelKindText } from "./labelKinds";

interface Props {
  kind: LabelKind;
  text: LabelKindText;
  /** The one to archive; closed while null. */
  label: LabelSummary | null;
  onClose: () => void;
}

/** Asks before archiving a type or status. */
export function ArchiveLabelModal({ kind, text, label, onClose }: Props) {
  const archive = useArchiveLabel(kind);
  const { reset } = archive;
  useEffect(() => {
    reset();
  }, [label, reset]);

  const count = label?.organization_count ?? 0;
  const title = `Archive ${text.singular}`;
  return (
    <Modal opened={label !== null} onClose={onClose} title={title} centered>
      {label !== null && (
        <Stack gap="md">
          {archive.error !== null && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {archive.error.message}
            </Alert>
          )}
          <Text size="sm">
            Archive the {text.noun} <b>{label.name}</b>? It will no longer be offered when creating
            or editing organizations.{" "}
            {count === 0
              ? "No organizations have it."
              : count === 1
                ? "The 1 organization that has it keeps it."
                : `The ${String(count)} organizations that have it keep it.`}
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={archive.isPending}
              onClick={() => {
                archive.mutate(label.id, { onSuccess: onClose });
              }}
            >
              {title}
            </Button>
          </Group>
        </Stack>
      )}
    </Modal>
  );
}
