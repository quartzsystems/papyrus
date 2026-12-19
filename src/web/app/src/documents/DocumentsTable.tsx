// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Anchor, Badge, Checkbox, Group, Stack, Text, Tooltip } from "@mantine/core";
import {
  IconArchive,
  IconArchiveOff,
  IconFileText,
  IconFlag,
  IconFolder,
  IconPencil,
  IconTrash,
} from "@tabler/icons-react";
import { useState } from "react";
import { Link } from "@tanstack/react-router";
import { useCan } from "../auth/guards";
import { DataTable, type Column } from "../components/DataTable";
import classes from "../folders/FolderTable.module.css";
import type { DocumentFolder, DocumentView } from "./queries";

/** A row: a folder (with how many documents it holds) or a document. */
export type DocumentRow =
  | { kind: "folder"; folder: DocumentFolder; count: number }
  | { kind: "document"; document: DocumentView };

/** A row's key in the selection: a document's id, or "folder:" and a folder's id. */
export const documentRowKey = (r: DocumentRow) =>
  r.kind === "folder" ? `folder:${r.folder.id}` : r.document.id;

export const countDocuments = (n: number) => (n === 1 ? "1 Document" : `${String(n)} Documents`);

const DAY = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", year: "numeric" });
const TIME = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

/** "Sep 23, 2026 - 05:02 PM". */
export function formatUpdated(iso: string): string {
  const at = new Date(iso);
  return `${DAY.format(at)} - ${TIME.format(at)}`;
}

/** When a document last changed: when it was made, until it is changed. */
export const lastUpdated = (d: DocumentView) => d.updated_at ?? d.created_at;

interface Props {
  /** The organization's short id. */
  organization: string;
  rows: readonly DocumentRow[];
  selected: ReadonlySet<string>;
  onSelectedChange: (selected: Set<string>) => void;
  onRenameFolder: (folder: DocumentFolder) => void;
  onDeleteFolder: (row: { folder: DocumentFolder; count: number }) => void;
  onArchive: (documents: DocumentView[]) => void;
  onRestore: (document: DocumentView) => void;
  /** The documents being dragged, or `null`; shared with other drop targets. */
  dragging: readonly string[] | null;
  onDraggingChange: (ids: string[] | null) => void;
  /** Documents dropped on a folder. */
  onMove: (ids: readonly string[], folder: string) => void;
}

/** Folders, then documents: who changed them and when, edit and archive. */
export function DocumentsTable({
  organization,
  rows,
  selected,
  onSelectedChange,
  onRenameFolder,
  onDeleteFolder,
  onArchive,
  onRestore,
  dragging,
  onDraggingChange,
  onMove,
}: Props) {
  const canEdit = useCan("documentation.edit");
  const canArchive = useCan("documentation.delete");
  const [dropTarget, setDropTarget] = useState<string | null>(null);
  const keys = rows.map(documentRowKey);
  const all = keys.length > 0 && keys.every((k) => selected.has(k));
  const some = keys.some((k) => selected.has(k));
  const toggle = (id: string) => {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    onSelectedChange(next);
  };

  // Sorted by name A to Z, folders come first.
  const byName = (r: DocumentRow) =>
    r.kind === "folder" ? `0 ${r.folder.name}` : `1 ${r.document.name}`;

  const columns: Column<DocumentRow>[] = [
    {
      key: "select",
      header: "Select",
      width: "3rem",
      resizable: false,
      headerContent: (
        <Checkbox
          aria-label="Select all"
          checked={all}
          indeterminate={some && !all}
          onChange={() => {
            onSelectedChange(all ? new Set() : new Set(keys));
          }}
        />
      ),
      render: (r) => (
        <Checkbox
          aria-label={`Select ${r.kind === "folder" ? `folder ${r.folder.name}` : r.document.name}`}
          checked={selected.has(documentRowKey(r))}
          onChange={() => {
            toggle(documentRowKey(r));
          }}
        />
      ),
    },
    {
      key: "flag",
      header: "Flag",
      headerContent: <IconFlag aria-hidden size="1rem" stroke={1.75} />,
      width: "3.5rem",
      align: "center",
      resizable: false,
      // Flags come later.
      render: () => null,
    },
    {
      key: "name",
      header: "Name",
      sortValue: byName,
      render: (r) =>
        r.kind === "folder" ? (
          <Group gap="xs" wrap="nowrap" align="flex-start">
            <IconFolder
              aria-hidden
              size="1.125rem"
              stroke={1.75}
              color="var(--mantine-color-dimmed)"
              className={classes.folderIcon}
            />
            <Stack gap={0} miw={0}>
              <Group gap={4} wrap="nowrap">
                <Anchor
                  size="sm"
                  fw={500}
                  c="inherit"
                  truncate
                  renderRoot={(props) => (
                    <Link
                      to="/organizations/$shortId/documents"
                      params={{ shortId: organization }}
                      search={{ folder: r.folder.id }}
                      {...props}
                    />
                  )}
                >
                  {r.folder.name}
                </Anchor>
                {canEdit && (
                  <Tooltip label="Rename folder" openDelay={400}>
                    <ActionIcon
                      variant="subtle"
                      color="gray"
                      size="sm"
                      aria-label={`Rename folder ${r.folder.name}`}
                      onClick={() => {
                        onRenameFolder(r.folder);
                      }}
                    >
                      <IconPencil aria-hidden size="0.875rem" stroke={1.75} />
                    </ActionIcon>
                  </Tooltip>
                )}
              </Group>
              <Text size="xs" c="dimmed">
                {countDocuments(r.count)}
              </Text>
            </Stack>
          </Group>
        ) : (
          <Group gap="xs" wrap="nowrap">
            <IconFileText aria-hidden size="1rem" stroke={1.75} color="var(--mantine-color-dimmed)" />
            <Text size="sm" fw={500} truncate>
              {r.document.name}
            </Text>
            {r.document.archived_at !== null && (
              <Badge color="gray" variant="light" size="sm">
                Archived
              </Badge>
            )}
          </Group>
        ),
    },
    {
      key: "updated",
      header: "Updated",
      sortValue: (r) => (r.kind === "folder" ? 0 : Date.parse(lastUpdated(r.document))),
      render: (r) => (r.kind === "folder" ? null : formatUpdated(lastUpdated(r.document))),
    },
    {
      key: "updated_by",
      header: "Updated By",
      sortValue: (r) => (r.kind === "folder" ? "" : (r.document.updated_by_name ?? "")),
      render: (r) => (r.kind === "folder" ? null : r.document.updated_by_name),
    },
    {
      key: "owner",
      header: "Owner",
      sortValue: (r) => (r.kind === "folder" ? "" : (r.document.created_by_name ?? "")),
      render: (r) => (r.kind === "folder" ? null : r.document.created_by_name),
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      width: "6rem",
      resizable: false,
      render: (r) => {
        if (r.kind === "folder") {
          return canArchive ? (
            <Group gap={4} justify="flex-end" wrap="nowrap">
              <Tooltip label="Delete folder" openDelay={400}>
                <ActionIcon
                  variant="subtle"
                  color="red"
                  aria-label={`Delete folder ${r.folder.name}`}
                  onClick={() => {
                    onDeleteFolder(r);
                  }}
                >
                  <IconTrash aria-hidden size="1rem" stroke={1.75} />
                </ActionIcon>
              </Tooltip>
            </Group>
          ) : null;
        }
        const d = r.document;
        const archived = d.archived_at !== null;
        return (
          <Group gap={4} justify="flex-end" wrap="nowrap">
            {canEdit && !archived && (
              // There is no editor yet.
              <ActionIcon variant="subtle" color="gray" aria-label={`Edit ${d.name}`} disabled>
                <IconPencil aria-hidden size="1rem" stroke={1.75} />
              </ActionIcon>
            )}
            {canArchive &&
              (archived ? (
                <Tooltip label="Restore" openDelay={400}>
                  <ActionIcon
                    variant="subtle"
                    color="gray"
                    aria-label={`Restore ${d.name}`}
                    onClick={() => {
                      onRestore(d);
                    }}
                  >
                    <IconArchiveOff aria-hidden size="1rem" stroke={1.75} />
                  </ActionIcon>
                </Tooltip>
              ) : (
                <Tooltip label="Archive" openDelay={400}>
                  <ActionIcon
                    variant="subtle"
                    color="red"
                    aria-label={`Archive ${d.name}`}
                    onClick={() => {
                      onArchive([d]);
                    }}
                  >
                    <IconArchive aria-hidden size="1rem" stroke={1.75} />
                  </ActionIcon>
                </Tooltip>
              ))}
          </Group>
        );
      },
    },
  ];

  return (
    <DataTable
      id="documents"
      label="Documents"
      columns={columns}
      rows={rows}
      rowKey={documentRowKey}
      defaultSort={null}
      minWidth="52rem"
      rowProps={(r) => {
        if (r.kind === "document") {
          const d = r.document;
          if (!canEdit || d.archived_at !== null) return {};
          return {
            draggable: true,
            className: classes.draggable,
            "data-dragging": dragging?.includes(d.id) === true ? true : undefined,
            onDragStart: (e) => {
              // A selected row carries the whole selection with it.
              const ids = selected.has(d.id)
                ? rows.flatMap((x) =>
                    x.kind === "document" && selected.has(x.document.id) && x.document.archived_at === null
                      ? [x.document.id]
                      : [],
                  )
                : [d.id];
              e.dataTransfer.effectAllowed = "move";
              e.dataTransfer.setData("text/plain", ids.length === 1 ? d.name : `${String(ids.length)} documents`);
              onDraggingChange(ids);
            },
            onDragEnd: () => {
              onDraggingChange(null);
              setDropTarget(null);
            },
          };
        }
        const id = r.folder.id;
        return {
          className: classes.folderRow,
          "data-drop-target": dropTarget === id ? true : undefined,
          onDragOver: (e) => {
            if (dragging === null) return;
            e.preventDefault();
            e.dataTransfer.dropEffect = "move";
            setDropTarget(id);
          },
          onDragLeave: () => {
            setDropTarget((t) => (t === id ? null : t));
          },
          onDrop: (e) => {
            e.preventDefault();
            setDropTarget(null);
            if (dragging !== null) onMove(dragging, id);
            onDraggingChange(null);
          },
        };
      }}
    />
  );
}
