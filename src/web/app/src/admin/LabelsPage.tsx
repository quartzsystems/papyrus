// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Button,
  Center,
  Group,
  Loader,
  Stack,
  Text,
  Title,
  Tooltip,
} from "@mantine/core";
import { IconAlertCircle, IconArchive, IconPencil, IconPlus } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { RequirePermission } from "../auth/guards";
import { DataTable, type Column } from "../components/DataTable";
import { usePageTitle } from "../components/usePageTitle";
import { labelsQueryOptions, type LabelKind, type LabelSummary } from "../organizations/queries";
import { ArchiveLabelModal } from "./ArchiveLabelModal";
import { LABEL_KIND_TEXT } from "./labelKinds";
import { LabelNameModal } from "./LabelNameModal";

/** Admin page for the organization types or statuses: add, rename and archive. */
export function LabelsPage({ kind }: { kind: LabelKind }) {
  return (
    <RequirePermission permission="settings.manage">
      <Labels kind={kind} />
    </RequirePermission>
  );
}

function Labels({ kind }: { kind: LabelKind }) {
  const text = LABEL_KIND_TEXT[kind];
  usePageTitle(text.title);
  const labels = useQuery(labelsQueryOptions(kind));
  const [editing, setEditing] = useState<LabelSummary | "new" | null>(null);
  const [archiving, setArchiving] = useState<LabelSummary | null>(null);

  const columns: Column<LabelSummary>[] = [
    {
      key: "name",
      header: "Name",
      sortValue: (l) => l.name,
      render: (l) => (
        <Text size="sm" fw={500} truncate>
          {l.name}
        </Text>
      ),
    },
    {
      key: "organizations",
      header: "Organizations",
      sortValue: (l) => l.organization_count,
      render: (l) => l.organization_count,
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (l) => (
        <Group gap={4} justify="flex-end" wrap="nowrap">
          <Tooltip label="Rename" openDelay={400}>
            <ActionIcon
              variant="subtle"
              color="gray"
              aria-label={`Rename ${l.name}`}
              onClick={() => {
                setEditing(l);
              }}
            >
              <IconPencil aria-hidden size="1rem" stroke={1.75} />
            </ActionIcon>
          </Tooltip>
          <Tooltip label="Archive" openDelay={400}>
            <ActionIcon
              variant="subtle"
              color="red"
              aria-label={`Archive ${l.name}`}
              onClick={() => {
                setArchiving(l);
              }}
            >
              <IconArchive aria-hidden size="1rem" stroke={1.75} />
            </ActionIcon>
          </Tooltip>
        </Group>
      ),
    },
  ];

  return (
    <Stack gap="md">
      <Group justify="space-between" wrap="nowrap">
        <Title order={1}>{text.title}</Title>
        <Button
          leftSection={<IconPlus aria-hidden size="1rem" />}
          onClick={() => {
            setEditing("new");
          }}
        >
          New
        </Button>
      </Group>
      <Text size="sm" c="dimmed">
        {text.description} Archiving one stops it being offered; organizations that have it keep it.
      </Text>
      {labels.isPending && (
        <Center py="xl">
          <Loader size="sm" aria-label={`Loading ${text.title.toLowerCase()}`} />
        </Center>
      )}
      {labels.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          The {text.title.toLowerCase()} could not be loaded. {labels.error.message}
        </Alert>
      )}
      {labels.data !== undefined &&
        (labels.data.length === 0 ? (
          <Text size="sm" c="dimmed">
            None yet.
          </Text>
        ) : (
          <DataTable
            id={`organization-${kind}s`}
            label={text.title}
            columns={columns}
            rows={labels.data}
            rowKey={(l) => l.id}
          />
        ))}
      <LabelNameModal
        kind={kind}
        text={text}
        editing={editing}
        onClose={() => {
          setEditing(null);
        }}
      />
      <ArchiveLabelModal
        kind={kind}
        text={text}
        label={archiving}
        onClose={() => {
          setArchiving(null);
        }}
      />
    </Stack>
  );
}
