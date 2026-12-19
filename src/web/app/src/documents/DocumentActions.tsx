// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, Group } from "@mantine/core";
import { IconArchive, IconArchiveOff, IconCheck, IconPencil } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState, type ReactNode } from "react";
import { useCan } from "../auth/guards";
import { ArchiveDocumentsModal } from "./ArchiveDocumentsModal";
import { folderSearch } from "../folders/tree";
import { documentListQueryOptions, useSetDocumentsArchived, type DocumentView } from "./queries";

/** What the actor may do to an open document. */
export function useDocumentRights(document: DocumentView, organizationArchived: boolean) {
  const writable = !organizationArchived;
  const archived = document.archived_at !== null;
  return {
    canEdit: useCan("documentation.edit") && writable && !archived,
    canArchive: useCan("documentation.delete") && writable,
  };
}

/**
 * An open document's buttons, top right: `children` first, then Edit (Done
 * while editing) and Archive, or Restore once archived. Archiving goes back to
 * the folder it is listed in.
 */
export function DocumentActions({
  organization,
  document,
  canEdit,
  canArchive,
  editing,
  onEditing,
  className,
  children,
}: {
  organization: string;
  document: DocumentView;
  canEdit: boolean;
  canArchive: boolean;
  editing: boolean;
  onEditing: (editing: boolean) => void;
  className?: string;
  children?: ReactNode;
}) {
  const navigate = useNavigate();
  const archived = document.archived_at !== null;
  const [archiving, setArchiving] = useState(false);
  const restore = useSetDocumentsArchived();
  // The folder it is in, for going back to it.
  const folders = useQuery({
    ...documentListQueryOptions(organization),
    enabled: document.folder_id !== null,
  }).data?.folders;
  const folder = folders?.find((f) => f.id === document.folder_id);

  return (
    <Group gap="xs" wrap="nowrap" className={className}>
      {children}
      {canEdit &&
        (editing ? (
          <Button
            leftSection={<IconCheck aria-hidden size="1rem" />}
            onClick={() => {
              onEditing(false);
            }}
          >
            Done
          </Button>
        ) : (
          <Button
            variant="default"
            leftSection={<IconPencil aria-hidden size="1rem" />}
            onClick={() => {
              onEditing(true);
            }}
          >
            Edit
          </Button>
        ))}
      {canArchive &&
        (archived ? (
          <Button
            variant="default"
            leftSection={<IconArchiveOff aria-hidden size="1rem" />}
            loading={restore.isPending}
            onClick={() => {
              restore.mutate({ ids: [document.id], restore: true });
            }}
          >
            Restore
          </Button>
        ) : (
          <Button
            variant="default"
            color="red"
            leftSection={<IconArchive aria-hidden size="1rem" />}
            onClick={() => {
              setArchiving(true);
            }}
          >
            Archive
          </Button>
        ))}
      <ArchiveDocumentsModal
        documents={archiving ? [document] : null}
        onClose={() => {
          setArchiving(false);
        }}
        onArchived={() => {
          setArchiving(false);
          // Back to where it was listed.
          void navigate({
            to: "/organizations/$shortId/documents",
            params: { shortId: organization },
            search: folder === undefined ? {} : folderSearch(folder),
          });
        }}
      />
    </Group>
  );
}
