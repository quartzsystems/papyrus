// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Anchor, Badge, Checkbox, Group, Text, Tooltip } from "@mantine/core";
import {
  IconArchive,
  IconArchiveOff,
  IconCheck,
  IconClock,
  IconExternalLink,
  IconFolder,
  IconKey,
  IconPencil,
  IconUser,
} from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCan } from "../auth/guards";
import { DataTable, type Column } from "../components/DataTable";
import { CopyButton } from "./CopyButton";
import { oneTimeCode, openableUrl, revealPassword, type Folder, type PasswordView } from "./queries";

/** A row: a folder (with how many passwords it holds) or a password. */
export type Row =
  | { kind: "folder"; folder: Folder; count: number }
  | { kind: "password"; password: PasswordView };

const TYPE_LABELS: Record<PasswordView["type"], string> = { general: "General" };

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
  onArchive: (passwords: PasswordView[]) => void;
  onRestore: (password: PasswordView) => void;
}

/** Folders, then passwords: copy, open, edit and archive. */
export function PasswordsTable({
  organization,
  rows,
  selected,
  onSelectedChange,
  onRenameFolder,
  onArchive,
  onRestore,
}: Props) {
  const canEdit = useCan("documentation.edit");
  const canArchive = useCan("documentation.delete");
  const passwords = rows.flatMap((r) => (r.kind === "password" ? [r.password] : []));
  const all = passwords.length > 0 && passwords.every((p) => selected.has(p.id));
  const some = passwords.some((p) => selected.has(p.id));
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
          aria-label="Select all passwords"
          checked={all}
          indeterminate={some && !all}
          disabled={passwords.length === 0}
          onChange={() => {
            onSelectedChange(all ? new Set() : new Set(passwords.map((p) => p.id)));
          }}
        />
      ),
      render: (r) =>
        r.kind === "password" ? (
          <Checkbox
            aria-label={`Select ${r.password.name}`}
            checked={selected.has(r.password.id)}
            onChange={() => {
              toggle(r.password.id);
            }}
          />
        ) : null,
    },
    {
      key: "name",
      header: "Name",
      sortValue: byName,
      render: (r) =>
        r.kind === "folder" ? (
          <Group gap="xs" wrap="nowrap">
            <IconFolder aria-hidden size="1rem" stroke={1.75} color="var(--mantine-color-yellow-5)" />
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
            <Text span size="xs" c="dimmed">
              {r.count}
            </Text>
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
        if (r.kind === "folder") return null;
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
      rowKey={(r) => (r.kind === "folder" ? `folder:${r.folder.id}` : r.password.id)}
      defaultSort={null}
      minWidth="56rem"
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
