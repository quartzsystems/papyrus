// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Anchor,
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
  IconChevronRight,
  IconFileText,
  IconFileUpload,
  IconFolderPlus,
  IconPlus,
  IconSearch,
  IconTrash,
  IconVectorTriangle,
} from "@tabler/icons-react";
import { createFileRoute, Link } from "@tanstack/react-router";
import { useState } from "react";
import { useCan } from "../../../../auth/guards";
import { ArchiveDocumentsModal } from "../../../../documents/ArchiveDocumentsModal";
import { DocumentsTable, documentRowKey, type DocumentRow } from "../../../../documents/DocumentsTable";
import {
  documentListQueryOptions,
  useDeleteDocumentFolders,
  useMoveDocuments,
  useSaveDocumentFolder,
  useSetDocumentsArchived,
  type DocumentFolder,
  type DocumentView,
} from "../../../../documents/queries";
import { DeleteFoldersModal } from "../../../../folders/DeleteFoldersModal";
import { FolderModal } from "../../../../folders/FolderModal";
import { useCurrentOrganization, useOrganizationPageTitle } from "../../../../organizations/OrganizationPage";

interface DocumentsSearch {
  /** The folder being shown; absent for the top level. */
  folder?: string;
}

// An organization's documents: their own headings, without the organization's.
export const Route = createFileRoute("/_app/organizations/$shortId/documents")({
  staticData: { crumb: "Documents", organizationHeader: false },
  validateSearch: (search: Record<string, unknown>): DocumentsSearch =>
    typeof search.folder === "string" && search.folder !== "" ? { folder: search.folder } : {},
  component: DocumentsPage,
});

const COUNT = new Intl.NumberFormat();

function matches(d: DocumentView, q: string): boolean {
  return [d.name, d.created_by_name ?? "", d.updated_by_name ?? ""].some((f) =>
    f.toLowerCase().includes(q),
  );
}

function DocumentsPage() {
  useOrganizationPageTitle("Documents");
  const { shortId } = Route.useParams();
  const { folder: folderId } = Route.useSearch();
  const org = useCurrentOrganization().data;
  const writable = org !== undefined && org.archived_at === null;
  const canCreate = useCan("documentation.create") && writable;
  const canArchive = useCan("documentation.delete") && writable;
  const list = useQuery(documentListQueryOptions(shortId));
  const restore = useSetDocumentsArchived();
  const move = useMoveDocuments();
  const saveFolder = useSaveDocumentFolder(shortId);
  const deleteFolders = useDeleteDocumentFolders();

  const [search, setSearch] = useState("");
  const [includeArchived, setIncludeArchived] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [archiving, setArchiving] = useState<DocumentView[] | null>(null);
  const [editingFolder, setEditingFolder] = useState<DocumentFolder | "new" | null>(null);
  const [deletingFolders, setDeletingFolders] = useState<
    { folder: DocumentFolder; count: number }[] | null
  >(null);
  const [dragging, setDragging] = useState<string[] | null>(null);
  const [overTop, setOverTop] = useState(false);

  const q = search.trim().toLowerCase();
  const data = list.data;
  const folder = folderId === undefined ? undefined : data?.folders.find((f) => f.id === folderId);
  const visible = (data?.documents ?? []).filter((d) => includeArchived || d.archived_at === null);
  const folderRow = (f: DocumentFolder): DocumentRow => ({
    kind: "folder",
    folder: f,
    count: visible.filter((d) => d.folder_id === f.id).length,
  });
  const documentRow = (d: DocumentView): DocumentRow => ({ kind: "document", document: d });

  // Searching looks in every folder; otherwise, the folder being shown.
  let rows: DocumentRow[] = [];
  if (data !== undefined) {
    if (q !== "") {
      rows = [
        ...data.folders.filter((f) => f.name.toLowerCase().includes(q)).map(folderRow),
        ...visible.filter((d) => matches(d, q)).map(documentRow),
      ];
    } else if (folderId !== undefined) {
      rows = visible.filter((d) => d.folder_id === folderId).map(documentRow);
    } else {
      rows = [
        ...data.folders.map(folderRow),
        ...visible.filter((d) => d.folder_id === null).map(documentRow),
      ];
    }
  }
  const shown = rows.filter((r) => r.kind === "document").length;
  const total = data?.documents.length ?? 0;
  const chosen = rows.flatMap((r) =>
    r.kind === "document" && selected.has(r.document.id) && r.document.archived_at === null
      ? [r.document]
      : [],
  );
  const chosenFolders = rows.flatMap((r) =>
    r.kind === "folder" && selected.has(documentRowKey(r)) ? [{ folder: r.folder, count: r.count }] : [],
  );
  const chosenCount = rows.filter((r) => selected.has(documentRowKey(r))).length;

  const clear = () => {
    setSelected(new Set());
  };

  return (
    <Stack gap="lg">
      <Group justify="space-between" wrap="nowrap">
        {folder === undefined ? (
          <Title order={1}>Documents</Title>
        ) : (
          <Group gap="xs" wrap="nowrap" miw={0}>
            <Title
              order={1}
              // Dropping documents here takes them out of the folder.
              px={4}
              bdrs="xs"
              bg={overTop ? "var(--mantine-primary-color-light)" : undefined}
              onDragOver={(e) => {
                if (dragging === null) return;
                e.preventDefault();
                setOverTop(true);
              }}
              onDragLeave={() => {
                setOverTop(false);
              }}
              onDrop={(e) => {
                e.preventDefault();
                setOverTop(false);
                if (dragging !== null) {
                  move.mutate({ ids: dragging, folder: null });
                  clear();
                }
                setDragging(null);
              }}
            >
              <Anchor
                inherit
                c="dimmed"
                underline="hover"
                renderRoot={(props) => (
                  <Link to="/organizations/$shortId/documents" params={{ shortId }} {...props} />
                )}
              >
                Documents
              </Anchor>
            </Title>
            <IconChevronRight aria-hidden size="1.5rem" color="var(--mantine-color-dimmed)" />
            <Title order={1} style={{ overflowWrap: "anywhere" }}>
              {folder.name}
            </Title>
          </Group>
        )}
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
              {/* Documents, uploads and canvases are not built yet. */}
              <Menu.Item leftSection={<IconFileText aria-hidden size="1rem" />}>Document</Menu.Item>
              <Menu.Item
                leftSection={<IconFolderPlus aria-hidden size="1rem" />}
                onClick={() => {
                  setEditingFolder("new");
                }}
              >
                Folder
              </Menu.Item>
              <Menu.Item leftSection={<IconFileUpload aria-hidden size="1rem" />}>File Upload</Menu.Item>
              <Menu.Item leftSection={<IconVectorTriangle aria-hidden size="1rem" />}>Canvas</Menu.Item>
            </Menu.Dropdown>
          </Menu>
        )}
      </Group>

      <Stack gap="sm">
        <Group gap="md" wrap="nowrap">
          <TextInput
            aria-label="Search documents"
            placeholder="Search by name, owner or who updated it"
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
            The documents could not be moved. {move.error.message}
          </Alert>
        )}
        {list.isPending && (
          <Center py="xl">
            <Loader size="sm" aria-label="Loading documents" />
          </Center>
        )}
        {list.error !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The documents could not be loaded. {list.error.message}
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
              ? `No documents match “${search.trim()}”.`
              : folder !== undefined
                ? "This folder is empty."
                : "No documents yet."}
          </Text>
        )}
        {rows.length > 0 && (
          <DocumentsTable
            organization={shortId}
            rows={rows}
            selected={selected}
            onSelectedChange={setSelected}
            onRenameFolder={setEditingFolder}
            onDeleteFolder={(f) => {
              setDeletingFolders([f]);
            }}
            onArchive={setArchiving}
            dragging={dragging}
            onDraggingChange={setDragging}
            onMove={(ids, folder) => {
              move.mutate({ ids, folder });
              clear();
            }}
            onRestore={(d) => {
              restore.mutate({ ids: [d.id], restore: true });
            }}
          />
        )}
      </Stack>

      <FolderModal
        folder={editingFolder}
        save={saveFolder}
        onClose={() => {
          setEditingFolder(null);
        }}
      />
      <DeleteFoldersModal
        folders={deletingFolders}
        remove={deleteFolders}
        noun={{ one: "document", many: "documents" }}
        onClose={() => {
          setDeletingFolders(null);
        }}
        onDeleted={() => {
          setDeletingFolders(null);
          clear();
        }}
      />
      <ArchiveDocumentsModal
        documents={archiving}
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
