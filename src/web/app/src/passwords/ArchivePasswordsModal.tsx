// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Modal, Stack, Text } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useSetArchived, type PasswordView } from "./queries";

interface Props {
  /** The passwords to archive; `null` while closed. */
  passwords: readonly PasswordView[] | null;
  onClose: () => void;
  onArchived: () => void;
}

/** Confirms archiving one or more passwords. */
export function ArchivePasswordsModal({ passwords, onClose, onArchived }: Props) {
  const archive = useSetArchived();
  const one = passwords?.length === 1 ? passwords[0] : undefined;
  return (
    <Modal
      opened={passwords !== null}
      onClose={() => {
        archive.reset();
        onClose();
      }}
      title={one === undefined ? "Archive Passwords" : "Archive Password"}
      centered
    >
      {passwords !== null && (
        <Stack gap="md">
          {archive.isError && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {archive.error.message}
            </Alert>
          )}
          <Text size="sm">
            {one === undefined ? (
              <>Archive {passwords.length} passwords?</>
            ) : (
              <>
                Archive <strong>{one.name}</strong>?
              </>
            )}{" "}
            Archived passwords are kept and can be restored; they are hidden unless you include them.
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button variant="default" onClick={onClose} data-autofocus>
              Cancel
            </Button>
            <Button
              color="red.8"
              loading={archive.isPending}
              onClick={() => {
                archive.mutate({ ids: passwords.map((p) => p.id) }, { onSuccess: onArchived });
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
