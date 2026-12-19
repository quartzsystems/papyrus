// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Anchor, Badge, Checkbox, Group, Stack, Text, Tooltip } from "@mantine/core";
import {
  IconArchive,
  IconArchiveOff,
  IconCheck,
  IconClock,
  IconExternalLink,
  IconFolder,
  IconKey,
  IconPencil,
  IconTrash,
  IconUser,
} from "@tabler/icons-react";
import { useState } from "react";
import { Link } from "@tanstack/react-router";
import { useCan } from "../auth/guards";
import { DataTable, type Column } from "../components/DataTable";
import { CopyButton } from "./CopyButton";
import { oneTimeCode, openableUrl, revealPassword, type Folder, type PasswordView } from "./queries";
import classes from "../folders/FolderTable.module.css";

/** A row: a folder (with how many passwords it holds) or a password. */
export type Row =
  | { kind: "folder"; folder: Folder; count: number }
  | { kind: "password"; password: PasswordView };

const TYPE_LABELS: Record<PasswordView["type"], string> = { general: "General" };

/** A row's key in the selection: a password's id, or "folder:" and a folder's id. */
export const rowKey = (r: Row) => (r.kind === "folder" ? `folder:${r.folder.id}` : r.password.id);

export const countPasswords = (n: number) => (n === 1 ? "1 Password" : `${String(n)} Passwords`);

function None() {
  return (
    <Text span size="sm" c="dimmed">
      —
    </Text>
  );
}

interface Props {
  /** The organization's short id. */
  organization: string;
  rows: readonly Row[];
  selected: ReadonlySet<string>;
  onSelectedChange: (selected: Set<string>) => void;
  onRenameFolder: (folder: Folder) => void;
  onDeleteFolder: (row: { folder: Folder; count: number }) => void;
  onArchive: (passwords: PasswordView[]) => void;
  onRestore: (password: PasswordView) => void;
  /** The passwords being dragged, or `null`; shared with other drop targets. */
  dragging: readonly string[] | null;
  onDraggingChange: (ids: string[] | null) => void;
  /** Passwords dropped on a folder. */
  onMove: (ids: readonly string[], folder: string) => void;
}

/** Folders, then passwords: copy, open, edit and archive. */
export function PasswordsTable({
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
  const keys = rows.map(rowKey);
  const all = keys.length > 0 && keys.every((k) => selected.has(k));
  const some = keys.some((k) => selected.has(k));
  const toggle = (id: string) => {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    onSelectedChange(next);
  };

  // Sorted by name A to Z, folders come first.
  const byName = (r: Row) => (r.kind === "folder" ? `0 ${r.folder.name}` : `1 ${r.password.name}`);

  const columns: Column<Row>[] = [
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
          aria-label={`Select ${r.kind === "folder" ? `folder ${r.folder.name}` : r.password.name}`}
          checked={selected.has(rowKey(r))}
          onChange={() => {
            toggle(rowKey(r));
          }}
        />
      ),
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
                  to="/organizations/$shortId/passwords"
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
                {countPasswords(r.count)}
              </Text>
            </Stack>
          </Group>
        ) : (
          <Group gap="xs" wrap="nowrap">
            <IconKey aria-hidden size="1rem" stroke={1.75} color="var(--mantine-color-dimmed)" />
            <Anchor
              size="sm"
              fw={500}
              c="inherit"
              truncate
              renderRoot={(props) => (
                <Link
                  to="/organizations/$shortId/passwords/$passwordId"
                  params={{ shortId: organization, passwordId: String(r.password.short_id) }}
                  {...props}
                />
              )}
            >
              {r.password.name}
            </Anchor>
            {r.password.archived_at !== null && (
              <Badge color="gray" variant="light" size="sm">
                Archived
              </Badge>
            )}
          </Group>
        ),
    },
    {
      key: "quick",
      header: "Quick Actions",
      headerContent: <span />,
      width: "9.5rem",
      resizable: false,
      render: (r) => (r.kind === "password" ? <QuickActions password={r.password} /> : null),
    },
    {
      key: "username",
      header: "Username",
      sortValue: (r) => (r.kind === "folder" ? "" : r.password.username),
      render: (r) =>
        r.kind === "folder" ? null : r.password.username === "" ? <None /> : r.password.username,
    },
    {
      key: "type",
      header: "Type",
      width: "7rem",
      render: (r) => (r.kind === "folder" ? null : TYPE_LABELS[r.password.type]),
    },
    {
      key: "category",
      header: "Category",
      sortValue: (r) => (r.kind === "folder" ? "" : r.password.category),
      render: (r) =>
        r.kind === "folder" ? null : r.password.category === "" ? <None /> : r.password.category,
    },
    {
      key: "otp",
      header: "OTP",
      width: "5rem",
      align: "center",
      render: (r) =>
        r.kind === "password" && r.password.has_otp ? (
          <IconCheck
            role="img"
            aria-label="Has a one-time password"
            size="1.125rem"
            stroke={2.25}
            color="var(--mantine-color-green-6)"
          />
        ) : null,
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
        const p = r.password;
        const archived = p.archived_at !== null;
        return (
          <Group gap={4} justify="flex-end" wrap="nowrap">
            {canEdit && !archived && (
              <Tooltip label="Edit" openDelay={400}>
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  aria-label={`Edit ${p.name}`}
                  renderRoot={(props) => (
                    <Link
                      to="/organizations/$shortId/passwords/$passwordId/edit"
                      params={{ shortId: organization, passwordId: String(p.short_id) }}
                      {...props}
                    />
                  )}
                >
                  <IconPencil aria-hidden size="1rem" stroke={1.75} />
                </ActionIcon>
              </Tooltip>
            )}
            {canArchive &&
              (archived ? (
                <Tooltip label="Restore" openDelay={400}>
                  <ActionIcon
                    variant="subtle"
                    color="gray"
                    aria-label={`Restore ${p.name}`}
                    onClick={() => {
                      onRestore(p);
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
                    aria-label={`Archive ${p.name}`}
                    onClick={() => {
                      onArchive([p]);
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
      id="passwords"
      label="Passwords"
      columns={columns}
      rows={rows}
      rowKey={rowKey}
      defaultSort={null}
      minWidth="56rem"
      rowProps={(r) => {
        if (r.kind === "password") {
          const p = r.password;
          if (!canEdit || p.archived_at !== null) return {};
          return {
            draggable: true,
            className: classes.draggable,
            "data-dragging": dragging?.includes(p.id) === true ? true : undefined,
            onDragStart: (e) => {
              // A selected row carries the whole selection with it.
              const ids = selected.has(p.id)
                ? rows.flatMap((x) =>
                    x.kind === "password" && selected.has(x.password.id) && x.password.archived_at === null
                      ? [x.password.id]
                      : [],
                  )
                : [p.id];
              e.dataTransfer.effectAllowed = "move";
              e.dataTransfer.setData("text/plain", ids.length === 1 ? p.name : `${String(ids.length)} passwords`);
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

/** Copy the username, the password or the code, and open the URL. */
function QuickActions({ password: p }: { password: PasswordView }) {
  const url = openableUrl(p.url);
  return (
    <Group gap={2} wrap="nowrap">
      <CopyButton
        label={`Copy username of ${p.name}`}
        value={() => p.username}
        disabled={p.username === ""}
        icon={<IconUser aria-hidden size="1rem" stroke={1.75} />}
      />
      <CopyButton
        label={`Copy password of ${p.name}`}
        value={() => revealPassword(p.id)}
        disabled={!p.has_password}
        icon={<IconKey aria-hidden size="1rem" stroke={1.75} />}
      />
      <CopyButton
        label={`Copy one-time password of ${p.name}`}
        value={() => oneTimeCode(p.id).then((c) => c.code)}
        disabled={!p.has_otp}
        icon={<IconClock aria-hidden size="1rem" stroke={1.75} />}
      />
      <Tooltip label="Open in new tab" openDelay={400}>
        <ActionIcon
          variant="subtle"
          color="gray"
          aria-label={`Open ${p.name} in a new tab`}
          disabled={url === null}
          component="a"
          href={url ?? undefined}
          target="_blank"
          rel="noopener noreferrer"
        >
          <IconExternalLink aria-hidden size="1rem" stroke={1.75} />
        </ActionIcon>
      </Tooltip>
    </Group>
  );
}
