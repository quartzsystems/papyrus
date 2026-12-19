// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Center,
  Checkbox,
  Group,
  Loader,
  Menu,
  Paper,
  Stack,
  Text,
  TextInput,
  Title,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconArchive,
  IconChevronDown,
  IconFolderPlus,
  IconKey,
  IconPlus,
  IconSearch,
  IconTrash,
} from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useCan } from "../../../../../auth/guards";
import { useCurrentOrganization, useOrganizationPageTitle } from "../../../../../organizations/OrganizationPage";
import { ArchivePasswordsModal } from "../../../../../passwords/ArchivePasswordsModal";
import { DeleteFoldersModal } from "../../../../../folders/DeleteFoldersModal";
import { FolderModal } from "../../../../../folders/FolderModal";
import { folderByShortId, folderParam } from "../../../../../folders/tree";
import type { Dragging } from "../../../../../folders/useFolderDrag";
import { PasswordsTable, rowKey, type Row } from "../../../../../passwords/PasswordsTable";
import {
  passwordListQueryOptions,
  useDeleteFolders,
  useMovePasswordFolders,
  useMovePasswords,
  useSaveFolder,
  useSetArchived,
  type Folder,
  type PasswordView,
} from "../../../../../passwords/queries";

interface PasswordsSearch {
  /** The folder being shown; absent for the top level. */
  folder?: number;
}

export const Route = createFileRoute("/_app/organizations/$shortId/passwords/")({
  validateSearch: (search: Record<string, unknown>): PasswordsSearch =>
    folderParam(search),
  component: PasswordsPage,
});

const COUNT = new Intl.NumberFormat();

function matches(p: PasswordView, q: string): boolean {
  return [p.name, p.username, p.category, p.url].some((f) => f.toLowerCase().includes(q));
}

function PasswordsPage() {
  useOrganizationPageTitle("Passwords");
  const { shortId } = Route.useParams();
  const { folder: folderShortId } = Route.useSearch();
  const navigate = useNavigate();
  const org = useCurrentOrganization().data;
  const writable = org !== undefined && org.archived_at === null;
  const canCreate = useCan("documentation.create") && writable;
  const canArchive = useCan("documentation.delete") && writable;
  const list = useQuery(passwordListQueryOptions(shortId));
  const restore = useSetArchived();
  const move = useMovePasswords();
  const moveFolders = useMovePasswordFolders();
  const saveFolder = useSaveFolder(shortId);
  const deleteFolders = useDeleteFolders();

  const [search, setSearch] = useState("");
  const [includeArchived, setIncludeArchived] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [archiving, setArchiving] = useState<PasswordView[] | null>(null);
  const [editingFolder, setEditingFolder] = useState<Folder | "new" | null>(null);
  const [deletingFolders, setDeletingFolders] = useState<{ folder: Folder; count: number }[] | null>(
    null,
  );
  const clear = () => {
    setSelected(new Set());
  };
  const [dragging, setDragging] = useState<Dragging | null>(null);
  const [overTop, setOverTop] = useState(false);

  const q = search.trim().toLowerCase();
  const data = list.data;
  const folders = data?.folders ?? [];
  // The address names the folder by its short id; the rest goes by its id.
  const folder = folderByShortId(folders, folderShortId);
  const folderId = folderShortId === undefined ? undefined : (folder?.id ?? String(folderShortId));
  const visible = (data?.passwords ?? []).filter((p) => includeArchived || p.archived_at === null);
  const folderRow = (f: Folder): Row => ({
    kind: "folder",
    folder: f,
    count: visible.filter((p) => p.folder_id === f.id).length,
    subfolders: folders.filter((x) => x.parent_id === f.id).length,
  });
  const passwordRow = (p: PasswordView): Row => ({ kind: "password", password: p });

  // Searching looks in every folder; otherwise, what the folder being shown
  // (or the top level) holds.
  let rows: Row[] = [];
  if (data !== undefined) {
    const level = folderId ?? null;
    rows =
      q !== ""
        ? [
            ...folders.filter((f) => f.name.toLowerCase().includes(q)).map(folderRow),
            ...visible.filter((p) => matches(p, q)).map(passwordRow),
          ]
        : [
            ...folders.filter((f) => f.parent_id === level).map(folderRow),
            ...visible.filter((p) => p.folder_id === level).map(passwordRow),
          ];
  }
  const moveAll = (d: Dragging, target: string | null) => {
    if (d.items.length > 0) move.mutate({ ids: d.items, folder: target });
    if (d.folders.length > 0) moveFolders.mutate({ ids: d.folders, parent: target });
    clear();
  };
  const shown = rows.filter((r) => r.kind === "password").length;
  const total = data?.passwords.length ?? 0;
  const chosen = rows.flatMap((r) =>
    r.kind === "password" && selected.has(r.password.id) && r.password.archived_at === null
      ? [r.password]
      : [],
  );
  const chosenFolders = rows.flatMap((r) =>
    r.kind === "folder" && selected.has(rowKey(r))
      ? [{ folder: r.folder, count: r.count + r.subfolders }]
      : [],
  );
  const chosenCount = rows.filter((r) => selected.has(rowKey(r))).length;


  return (
    <Stack gap="lg">
      <Group justify="space-between" wrap="nowrap">
        <Title
          order={1}
          // In a folder, dropping passwords here takes them out of it.
          px={4}
          mx={-4}
          bdrs="xs"
          bg={overTop ? "var(--mantine-primary-color-light)" : undefined}
          onDragOver={(e) => {
            if (dragging === null || folderId === undefined) return;
            e.preventDefault();
            setOverTop(true);
          }}
          onDragLeave={() => {
            setOverTop(false);
          }}
          onDrop={(e) => {
            e.preventDefault();
            setOverTop(false);
            if (dragging !== null && folderId !== undefined) moveAll(dragging, null);
            setDragging(null);
          }}
        >
          Passwords
        </Title>
        {canCreate && (
          <Menu position="bottom-end" width="12rem">
            <Menu.Target>
              <Button
                leftSection={<IconPlus aria-hidden size="1rem" />}
                rightSection={<IconChevronDown aria-hidden size="1rem" />}
              >
                New
              </Button>
            </Menu.Target>
            <Menu.Dropdown>
              <Menu.Item
                leftSection={<IconKey aria-hidden size="1rem" />}
                onClick={() => {
                  void navigate({
                    to: "/organizations/$shortId/passwords/new",
                    params: { shortId },
                    search: folderShortId === undefined ? {} : { folder: folderShortId },
                  });
                }}
              >
                Password
              </Menu.Item>
              <Menu.Item
                leftSection={<IconFolderPlus aria-hidden size="1rem" />}
                onClick={() => {
                  setEditingFolder("new");
                }}
              >
                Folder
              </Menu.Item>
            </Menu.Dropdown>
          </Menu>
        )}
      </Group>

      <Stack gap="sm">
        <Group gap="md" wrap="nowrap">
          <TextInput
            aria-label="Search passwords"
            placeholder="Search by name, username, category or URL"
            leftSection={<IconSearch aria-hidden size="1rem" stroke={1.75} />}
            value={search}
            onChange={(e) => {
              setSearch(e.currentTarget.value);
              clear();
            }}
            style={{ flex: 1 }}
          />
          <Checkbox
            label="Include Archived"
            checked={includeArchived}
            onChange={(e) => {
              setIncludeArchived(e.currentTarget.checked);
              clear();
            }}
            style={{ whiteSpace: "nowrap" }}
          />
          {data !== undefined && (
            <Text size="sm" fw={600} style={{ whiteSpace: "nowrap" }} aria-live="polite">
              {COUNT.format(shown)} of {COUNT.format(total)}
            </Text>
          )}
        </Group>

        {chosenCount > 0 && (
          <Paper withBorder px="md" py="xs">
            <Group justify="space-between">
              <Text size="sm">
                {chosenCount === 1 ? "1 selected" : `${String(chosenCount)} selected`}
              </Text>
              <Group gap="xs">
                <Button variant="default" size="xs" onClick={clear}>
                  Clear Selection
                </Button>
                {canArchive && chosenFolders.length > 0 && (
                  <Button
                    color="red.8"
                    size="xs"
                    variant="outline"
                    leftSection={<IconTrash aria-hidden size="0.875rem" />}
                    onClick={() => {
                      setDeletingFolders(chosenFolders);
                    }}
                  >
                    {chosenFolders.length === 1 ? "Delete Folder" : "Delete Folders"}
                  </Button>
                )}
                {canArchive && chosen.length > 0 && (
                  <Button
                    color="red.8"
                    size="xs"
                    leftSection={<IconArchive aria-hidden size="0.875rem" />}
                    onClick={() => {
                      setArchiving(chosen);
                    }}
                  >
                    Archive
                  </Button>
                )}
              </Group>
            </Group>
          </Paper>
        )}

        {restore.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {restore.error.message}
          </Alert>
        )}
        {move.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The passwords could not be moved. {move.error.message}
          </Alert>
        )}
        {moveFolders.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The folders could not be moved. {moveFolders.error.message}
          </Alert>
        )}
        {list.isPending && (
          <Center py="xl">
            <Loader size="sm" aria-label="Loading passwords" />
          </Center>
        )}
        {list.error !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The passwords could not be loaded. {list.error.message}
          </Alert>
        )}
        {data !== undefined && folderId !== undefined && folder === undefined && (
          <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />}>
            There is no such folder.
          </Alert>
        )}
        {data !== undefined && rows.length === 0 && (folderId === undefined || folder !== undefined) && (
          <Text size="sm" c="dimmed">
            {q !== ""
              ? `No passwords match “${search.trim()}”.`
              : folder !== undefined
                ? "This folder is empty."
                : `No passwords yet.${canCreate ? " Choose New to add the first one." : ""}`}
          </Text>
        )}
        {rows.length > 0 && (
          <PasswordsTable
            organization={shortId}
            rows={rows}
            folders={folders}
            selected={selected}
            onSelectedChange={setSelected}
            onRenameFolder={setEditingFolder}
            onDeleteFolder={(f) => {
              setDeletingFolders([f]);
            }}
            onArchive={setArchiving}
            dragging={dragging}
            onDraggingChange={setDragging}
            onMove={moveAll}
            onRestore={(p) => {
              restore.mutate({ ids: [p.id], restore: true });
            }}
          />
        )}
      </Stack>

      <FolderModal
        folder={editingFolder}
        parent={folderId ?? null}
        save={saveFolder}
        onClose={() => {
          setEditingFolder(null);
        }}
      />
      <DeleteFoldersModal
        folders={deletingFolders}
        remove={deleteFolders}
        noun={{ one: "item", many: "items" }}
        onClose={() => {
          setDeletingFolders(null);
        }}
        onDeleted={() => {
          setDeletingFolders(null);
          clear();
        }}
      />
      <ArchivePasswordsModal
        passwords={archiving}
        onClose={() => {
          setArchiving(null);
        }}
        onArchived={() => {
          setArchiving(null);
          clear();
        }}
      />
    </Stack>
  );
}
