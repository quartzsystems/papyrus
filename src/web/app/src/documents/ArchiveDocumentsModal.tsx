// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useSetDocumentsArchived, type DocumentView } from "./queries";

interface Props {
  /** The documents to archive; `null` while closed. */
  documents: readonly DocumentView[] | null;
  onClose: () => void;
  onArchived: () => void;
}

/** Confirms archiving one or more documents. */
export function ArchiveDocumentsModal({ documents, onClose, onArchived }: Props) {
  const archive = useSetDocumentsArchived();
  const one = documents?.length === 1 ? documents[0] : undefined;
  return (
    <Modal
      opened={documents !== null}
      onClose={() => {
        archive.reset();
        onClose();
      }}
      title={one === undefined ? "Archive Documents" : "Archive Document"}
      centered
    >
      {documents !== null && (
        <Stack gap="md">
          {archive.isError && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {archive.error.message}
            </Alert>
          )}
          <Text size="sm">
            {one === undefined ? (
              <>Archive {documents.length} documents?</>
            ) : (
              <>
                Archive <strong>{one.name}</strong>?
              </>
            )}{" "}
            Archived documents are kept and can be restored; they are hidden unless you include them.
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={archive.isPending}
              onClick={() => {
                archive.mutate({ ids: documents.map((d) => d.id) }, { onSuccess: onArchived });
              }}
            >
              Archive
            </Button>
          </Group>
        </Stack>
      )}
    </Modal>
  );
}
