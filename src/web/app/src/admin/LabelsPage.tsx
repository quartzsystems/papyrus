// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Box,
  Button,
  Center,
  Group,
  Loader,
  Stack,
  Text,
  Title,
  Tooltip,
} from "@mantine/core";
import {
  IconAlertCircle,
  IconArchive,
  IconPencil,
  IconPlus,
} from "@tabler/icons-react";
import { useState } from "react";
import { RequirePermission } from "../auth/guards";
import { DataTable, type Column } from "../components/DataTable";
import { statusColor } from "../documents/statuses";
import { usePageTitle } from "../components/usePageTitle";
import { ArchiveLabelModal } from "./ArchiveLabelModal";
import type { AdminLabelKind } from "./labelKinds";
import { LABEL_LISTS, type LabelList, type LabelRow } from "./labelLists";
import { LabelNameModal } from "./LabelNameModal";

/**
 * Admin page for one of the Default Types lists, such as organization types
 * or password categories: add, rename and archive.
 */
export function LabelsPage({ kind }: { kind: AdminLabelKind }) {
  return (
    <RequirePermission permission="settings.manage">
      <Labels list={LABEL_LISTS[kind]} />
    </RequirePermission>
  );
}

function Labels({ list }: { list: LabelList }) {
  const { text } = list;
  usePageTitle(text.title);
  const labels = list.useRows();
  const [editing, setEditing] = useState<LabelRow | "new" | null>(null);
  const [archiving, setArchiving] = useState<LabelRow | null>(null);

  const columns: Column<LabelRow>[] = [
    {
      key: "name",
      header: "Name",
      sortValue: (l) => l.name,
      render: (l) => (
        <Group gap="xs" wrap="nowrap">
          {l.color !== undefined && (
            <Box
              aria-hidden
              w="0.625rem"
              h="0.625rem"
              bdrs="xl"
              style={{ flex: "none", backgroundColor: statusColor(l.color) }}
            />
          )}
          <Text size="sm" fw={500} truncate>
            {l.name}
          </Text>
        </Group>
      ),
    },
    {
      key: "count",
      header: text.countHeader,
      sortValue: (l) => l.count,
      render: (l) => l.count,
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (l) => (
        <Group gap={4} justify="flex-end" wrap="nowrap">
          <Tooltip
            label={list.withColor === true ? "Edit" : "Rename"}
            openDelay={400}
          >
            <ActionIcon
              variant="subtle"
              color="gray"
              aria-label={`${list.withColor === true ? "Edit" : "Rename"} ${l.name}`}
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
        {text.description} {text.renameNote} Archiving one stops it being
        offered; {text.holder[1]} that have it keep it.
      </Text>
      {labels.isPending && (
        <Center py="xl">
          <Loader
            size="sm"
            aria-label={`Loading ${text.title.toLowerCase()}`}
          />
        </Center>
      )}
      {labels.isError && (
        <Alert
          color="red"
          variant="light"
          icon={<IconAlertCircle aria-hidden />}
        >
          The {text.title.toLowerCase()} could not be loaded.{" "}
          {labels.error.message}
        </Alert>
      )}
      {labels.data !== undefined &&
        (labels.data.length === 0 ? (
          <Text size="sm" c="dimmed">
            None yet.
          </Text>
        ) : (
          <DataTable
            id={list.tableId}
            label={text.title}
            columns={columns}
            rows={labels.data}
            rowKey={(l) => l.id}
          />
        ))}
      <LabelNameModal
        list={list}
        editing={editing}
        onClose={() => {
          setEditing(null);
        }}
      />
      <ArchiveLabelModal
        list={list}
        label={archiving}
        onClose={() => {
          setArchiving(null);
        }}
      />
    </Stack>
  );
}
