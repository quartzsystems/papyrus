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
  IconFileText,
  IconFileUpload,
  IconFolderPlus,
  IconPlus,
  IconSearch,
  IconTrash,
  IconVectorTriangle,
} from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { useCan } from "../../../../../auth/guards";
import { ArchiveDocumentsModal } from "../../../../../documents/ArchiveDocumentsModal";
import { DocumentsTable, documentRowKey, type DocumentRow } from "../../../../../documents/DocumentsTable";
import {
  documentListQueryOptions,
  useCreateDocument,
  useUploadDocument,
  useDeleteDocumentFolders,
  useMoveDocumentFolders,
  useMoveDocuments,
  useSaveDocumentFolder,
  useSetDocumentsArchived,
  type DocumentFolder,
  type DocumentView,
} from "../../../../../documents/queries";
import { DeleteFoldersModal } from "../../../../../folders/DeleteFoldersModal";
import { FolderModal } from "../../../../../folders/FolderModal";
import { folderByShortId, folderParam } from "../../../../../folders/tree";
import type { Dragging } from "../../../../../folders/useFolderDrag";
import { useCurrentOrganization, useOrganizationPageTitle } from "../../../../../organizations/OrganizationPage";

export interface DocumentsSearch {
  /** The folder being shown; absent for the top level. */
  folder?: number;
}

export const Route = createFileRoute("/_app/organizations/$shortId/documents/")({
  validateSearch: (search: Record<string, unknown>): DocumentsSearch =>
    folderParam(search),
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
  const { folder: folderShortId } = Route.useSearch();
  const org = useCurrentOrganization().data;
  const writable = org !== undefined && org.archived_at === null;
  const canCreate = useCan("documentation.create") && writable;
  const canArchive = useCan("documentation.delete") && writable;
  const list = useQuery(documentListQueryOptions(shortId));
  const restore = useSetDocumentsArchived();
  const move = useMoveDocuments();
  const create = useCreateDocument(shortId);
  const upload = useUploadDocument(shortId);
  const filePicker = useRef<HTMLInputElement>(null);
  const navigate = useNavigate();
  const moveFolders = useMoveDocumentFolders();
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
  const visible = (data?.documents ?? []).filter((d) => includeArchived || d.archived_at === null);
  const folderRow = (f: DocumentFolder): DocumentRow => ({
    kind: "folder",
    folder: f,
    count: visible.filter((d) => d.folder_id === f.id).length,
    subfolders: folders.filter((x) => x.parent_id === f.id).length,
  });
  const documentRow = (d: DocumentView): DocumentRow => ({ kind: "document", document: d });

  // Searching looks in every folder; otherwise, what the folder being shown
  // (or the top level) holds.
  let rows: DocumentRow[] = [];
  if (data !== undefined) {
    const level = folderId ?? null;
    rows =
      q !== ""
        ? [
            ...folders.filter((f) => f.name.toLowerCase().includes(q)).map(folderRow),
            ...visible.filter((d) => matches(d, q)).map(documentRow),
          ]
        : [
            ...folders.filter((f) => f.parent_id === level).map(folderRow),
            ...visible.filter((d) => d.folder_id === level).map(documentRow),
          ];
  }
  const moveAll = (d: Dragging, target: string | null) => {
    if (d.items.length > 0) move.mutate({ ids: d.items, folder: target });
    if (d.folders.length > 0) moveFolders.mutate({ ids: d.folders, parent: target });
    clear();
  };
  const shown = rows.filter((r) => r.kind === "document").length;
  const total = data?.documents.length ?? 0;
  const chosen = rows.flatMap((r) =>
    r.kind === "document" && selected.has(r.document.id) && r.document.archived_at === null
      ? [r.document]
      : [],
  );
  const chosenFolders = rows.flatMap((r) =>
    r.kind === "folder" && selected.has(documentRowKey(r))
      ? [{ folder: r.folder, count: r.count + r.subfolders }]
      : [],
  );
  const chosenCount = rows.filter((r) => selected.has(documentRowKey(r))).length;
  // A new written document opens in the editor; a canvas opens as it is.
  const createNew = (kind: "document" | "canvas") => {
    create.mutate(
      {
        name: kind === "document" ? "Untitled Document" : "Untitled Canvas",
        kind,
        folder_id: folderId ?? null,
      },
      {
        onSuccess: (made) => {
          void navigate({
            to: "/organizations/$shortId/documents/$documentId",
            params: { shortId, documentId: String(made.short_id) },
            search: kind === "document" ? { mode: "edit" } : {},
          });
        },
      },
    );
  };

  return (
    <Stack gap="lg">
      <Group justify="space-between" wrap="nowrap">
        <Title
          order={1}
          // In a folder, dropping documents here takes them out of it.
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
          Documents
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
                leftSection={<IconFileText aria-hidden size="1rem" />}
                disabled={create.isPending}
                onClick={() => {
                  createNew("document");
                }}
              >
                Document
              </Menu.Item>
              <Menu.Item
                leftSection={<IconFolderPlus aria-hidden size="1rem" />}
                onClick={() => {
                  setEditingFolder("new");
                }}
              >
                Folder
              </Menu.Item>
              <Menu.Item
                leftSection={<IconFileUpload aria-hidden size="1rem" />}
                disabled={upload.isPending}
                onClick={() => {
                  filePicker.current?.click();
                }}
              >
                File Upload
              </Menu.Item>
              <Menu.Item
                leftSection={<IconVectorTriangle aria-hidden size="1rem" />}
                disabled={create.isPending}
                onClick={() => {
                  createNew("canvas");
                }}
              >
                Canvas
              </Menu.Item>
            </Menu.Dropdown>
            {/* The system's file picker, for File Upload: PDF and text files. */}
            <input
              ref={filePicker}
              type="file"
              accept=".pdf,.txt,application/pdf,text/plain"
              hidden
              aria-label="File to upload"
              onChange={(e) => {
                const file = e.currentTarget.files?.[0];
                // The same file can be chosen again.
                e.currentTarget.value = "";
                if (file === undefined) return;
                // It joins the list; it is opened from there.
                upload.mutate({ file, folder: folderId ?? null });
              }}
            />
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

        {upload.isPending && (
          <Alert color="gray" variant="light" icon={<Loader size="xs" />}>
            Uploading {upload.variables.file.name}…
          </Alert>
        )}
        {upload.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {upload.variables.file.name} could not be uploaded. {upload.error.message}
          </Alert>
        )}
        {create.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The {create.variables.kind === "canvas" ? "canvas" : "document"} could not be created.{" "}
            {create.error.message}
          </Alert>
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
        {moveFolders.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The folders could not be moved. {moveFolders.error.message}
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
            onRestore={(d) => {
              restore.mutate({ ids: [d.id], restore: true });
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
