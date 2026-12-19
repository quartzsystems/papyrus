// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useEffect } from "react";
import type { LabelList, LabelRow } from "./labelLists";

interface Props {
  list: LabelList;
  /** The one to archive; closed while null. */
  label: LabelRow | null;
  onClose: () => void;
}

/** Asks before archiving an entry of a Default Types list. */
export function ArchiveLabelModal({ list, label, onClose }: Props) {
  const { text } = list;
  const [one, many] = text.holder;
  const archive = list.useArchive();
  const { reset } = archive;
  useEffect(() => {
    reset();
  }, [label, reset]);

  const count = label?.count ?? 0;
  const title = `Archive ${text.singular}`;
  return (
    <Modal opened={label !== null} onClose={onClose} title={title} centered>
      {label !== null && (
        <Stack gap="md">
          {archive.error !== null && (
            <Alert
              color="red"
              variant="light"
              icon={<IconAlertCircle aria-hidden />}
            >
              {archive.error.message}
            </Alert>
          )}
          <Text size="sm">
            Archive the {text.noun} <b>{label.name}</b>?{" "}
            {`It will no longer be offered ${text.offered}. `}
            {count === 0
              ? `No ${many} have it.`
              : count === 1
                ? `The 1 ${one} that has it keeps it.`
                : `The ${String(count)} ${many} that have it keep it.`}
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
