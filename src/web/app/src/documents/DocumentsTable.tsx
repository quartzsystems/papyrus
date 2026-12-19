// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Anchor, Badge, Box, Center, Checkbox, Group, Stack, Text, Tooltip } from "@mantine/core";
import {
  IconArchive,
  IconArchiveOff,
  IconFileText,
  IconFileTypePdf,
  IconFileTypeTxt,
  IconFlag,
  IconFolder,
  IconPencil,
  IconTrash,
  IconVectorTriangle,
} from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCan } from "../auth/guards";
import { DataTable, type Column } from "../components/DataTable";
import classes from "../folders/FolderTable.module.css";
import { folderSearch, holdsLabel } from "../folders/tree";
import { useFolderDrag, type Dragging } from "../folders/useFolderDrag";
import type { DocumentFolder, DocumentView } from "./queries";
import { statusColor } from "./statuses";

/** A row: a folder (with how many folders and documents it holds) or a document. */
export type DocumentRow =
  | { kind: "folder"; folder: DocumentFolder; count: number; subfolders: number }
  | { kind: "document"; document: DocumentView };

/** A row's key in the selection: a document's id, or "folder:" and a folder's id. */
export const documentRowKey = (r: DocumentRow) =>
  r.kind === "folder" ? `folder:${r.folder.id}` : r.document.id;


const DAY = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", year: "numeric" });
const TIME = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

/** "Sep 23, 2026 - 05:02 PM". */
/** Whether a document has a page to open: canvases and uploaded files, not yet written text. */
function opens(d: DocumentView): boolean {
  return d.kind !== "document";
}

/** What kind of document it is, at a glance. */
function DocumentIcon({ document }: { document: DocumentView }) {
  const Icon =
    document.kind === "canvas"
      ? IconVectorTriangle
      : document.file?.file_type === "pdf"
        ? IconFileTypePdf
        : document.file?.file_type === "text"
          ? IconFileTypeTxt
          : IconFileText;
  return <Icon aria-hidden size="1rem" stroke={1.75} color="var(--mantine-color-dimmed)" />;
}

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
  /** Every folder of the organization, to know which are inside which. */
  folders: readonly DocumentFolder[];
  selected: ReadonlySet<string>;
  onSelectedChange: (selected: Set<string>) => void;
  onRenameFolder: (folder: DocumentFolder) => void;
  onDeleteFolder: (row: { folder: DocumentFolder; count: number }) => void;
  onArchive: (documents: DocumentView[]) => void;
  onRestore: (document: DocumentView) => void;
  /** What is being dragged, or `null`; shared with other drop targets. */
  dragging: Dragging | null;
  onDraggingChange: (dragging: Dragging | null) => void;
  /** Documents and folders dropped on a folder. */
  onMove: (dragging: Dragging, folder: string) => void;
}

/** Folders, then documents: who changed them and when, edit and archive. */
export function DocumentsTable({
  organization,
  rows,
  folders,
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
  const rowProps = useFolderDrag({
    rows,
    describe: (r: DocumentRow) =>
      r.kind === "folder"
        ? { kind: "folder", id: r.folder.id, name: r.folder.name }
        : {
            kind: "item",
            id: r.document.id,
            name: r.document.name,
            archived: r.document.archived_at !== null,
          },
    folders,
    selected,
    enabled: canEdit,
    noun: "items",
    dragging,
    onDraggingChange,
    onMove,
  });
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
      header: "Status",
      headerLabel: <IconFlag aria-hidden size="1rem" stroke={1.75} className={classes.headerIcon} />,
      width: "4.5rem",
      align: "center",
      resizable: false,
      // Folders first, then by status name; documents without one last.
      sortValue: (r) =>
        r.kind === "folder" ? "0" : r.document.status === null ? "2" : `1 ${r.document.status.name}`,
      render: (r) =>
        r.kind === "document" && r.document.status !== null ? (
          <Center>
            <Tooltip label={r.document.status.name} openDelay={200}>
              <Box
                role="img"
                aria-label={`Status: ${r.document.status.name}`}
                w="0.625rem"
                h="0.625rem"
                bdrs="xl"
                style={{ backgroundColor: statusColor(r.document.status.color) }}
              />
            </Tooltip>
          </Center>
        ) : null,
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
                      search={folderSearch(r.folder)}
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
                {holdsLabel(r.subfolders, r.count, { one: "Document", many: "Documents" })}
              </Text>
            </Stack>
          </Group>
        ) : (
          <Group gap="xs" wrap="nowrap">
            <DocumentIcon document={r.document} />
            {opens(r.document) ? (
              <Anchor
                size="sm"
                fw={500}
                c="inherit"
                truncate
                renderRoot={(props) => (
                  <Link
                    to="/organizations/$shortId/documents/$documentId"
                    params={{ shortId: organization, documentId: String(r.document.short_id) }}
                    {...props}
                  />
                )}
              >
                {r.document.name}
              </Anchor>
            ) : (
              <Text size="sm" fw={500} truncate>
                {r.document.name}
              </Text>
            )}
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
            {canEdit &&
              !archived &&
              // An uploaded file is shown as it is: there is nothing of it to edit.
              d.kind !== "file" &&
              (opens(d) ? (
                <Tooltip label="Edit" openDelay={400}>
                  <ActionIcon
                    variant="subtle"
                    color="gray"
                    aria-label={`Edit ${d.name}`}
                    renderRoot={(props) => (
                      <Link
                        to="/organizations/$shortId/documents/$documentId"
                        params={{ shortId: organization, documentId: String(d.short_id) }}
                        {...props}
                      />
                    )}
                  >
                    <IconPencil aria-hidden size="1rem" stroke={1.75} />
                  </ActionIcon>
                </Tooltip>
              ) : (
                // There is no editor for written documents yet.
                <ActionIcon variant="subtle" color="gray" aria-label={`Edit ${d.name}`} disabled>
                  <IconPencil aria-hidden size="1rem" stroke={1.75} />
                </ActionIcon>
              ))}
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
      rowProps={rowProps}
    />
  );
}
