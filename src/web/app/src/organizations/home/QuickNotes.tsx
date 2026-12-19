// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Alert, Button, Group, Paper, Stack, Text, Textarea, Title, Tooltip } from "@mantine/core";
import { IconAlertCircle, IconNote, IconPencil } from "@tabler/icons-react";
import { useState } from "react";
import { useSetQuickNotes } from "./queries";

/** The most Quick Notes may hold, as the server allows. */
const MAX = 20_000;

/**
 * What everyone working for the organization should know first. Stored as
 * Markdown; shown and edited as plain text until the editor comes.
 */
export function QuickNotes({
  organizationId,
  notes,
  canEdit,
}: {
  organizationId: string;
  notes: string;
  canEdit: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const save = useSetQuickNotes(organizationId);
  const editing = draft !== null;

  return (
    <Stack gap="xs">
      <Group gap="xs" justify="space-between" wrap="nowrap">
        <Group gap="xs" wrap="nowrap">
          <IconNote aria-hidden size="1.25rem" stroke={1.5} />
          <Title order={2} size="h4" fw={400}>
            Quick Notes
          </Title>
        </Group>
        {canEdit && !editing && (
          <Tooltip label="Edit Quick Notes" openDelay={300}>
            <ActionIcon
              variant="subtle"
              color="gray"
              aria-label="Edit Quick Notes"
              onClick={() => {
                save.reset();
                setDraft(notes);
              }}
            >
              <IconPencil aria-hidden size="1rem" />
            </ActionIcon>
          </Tooltip>
        )}
      </Group>
      {editing ? (
        <Stack gap="sm">
          {save.error !== null && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {save.error.message}
            </Alert>
          )}
          <Textarea
            aria-label="Quick Notes"
            autosize
            minRows={6}
            maxRows={30}
            maxLength={MAX}
            autoFocus
            value={draft}
            onChange={(e) => {
              setDraft(e.currentTarget.value);
            }}
          />
          <Group gap="sm">
            <Button
              loading={save.isPending}
              onClick={() => {
                save.mutate(draft, {
                  onSuccess: () => {
                    setDraft(null);
                  },
                });
              }}
            >
              Save
            </Button>
            <Button
              variant="default"
              onClick={() => {
                setDraft(null);
              }}
            >
              Cancel
            </Button>
          </Group>
        </Stack>
      ) : (
        <Paper withBorder p="md">
          {notes.trim() === "" ? (
            <Text size="sm" c="dimmed">
              No Quick Notes yet.
            </Text>
          ) : (
            <Text size="sm" style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
              {notes}
            </Text>
          )}
        </Paper>
      )}
    </Stack>
  );
}
