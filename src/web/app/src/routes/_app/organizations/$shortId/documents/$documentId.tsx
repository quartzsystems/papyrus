// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Badge, Box, Button, Center, Group, Loader } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconArchive,
  IconArchiveOff,
  IconCheck,
  IconPencil,
} from "@tabler/icons-react";
import { createFileRoute, useNavigate, useParams } from "@tanstack/react-router";
import { useState } from "react";
import { ApiProblem } from "../../../../../api/problem";
import { useCan } from "../../../../../auth/guards";
import { Canvas, canvasClasses } from "../../../../../canvas/Canvas";
import { CanvasTitle } from "../../../../../canvas/CanvasTitle";
import { usePageTitle } from "../../../../../components/usePageTitle";
import { ArchiveDocumentsModal } from "../../../../../documents/ArchiveDocumentsModal";
import {
  documentListQueryOptions,
  documentQueryOptions,
  useSetDocumentsArchived,
  type DocumentView,
} from "../../../../../documents/queries";
import { folderPath } from "../../../../../folders/tree";
import type { TrailCrumb } from "../../../../../layout/Breadcrumbs";
import { useCurrentOrganization } from "../../../../../organizations/OrganizationPage";

function useCurrentDocument() {
  const { documentId } = useParams({ strict: false });
  return useQuery(documentQueryOptions(documentId ?? ""));
}

function DocumentCrumb(): string {
  return useCurrentDocument().data?.name ?? "Document";
}

/** The folders the document is in, between "Documents" and its name. */
function useFolderCrumbs(): TrailCrumb[] {
  const { shortId } = useParams({ strict: false });
  const folder = useCurrentDocument().data?.folder_id ?? null;
  const list = useQuery({
    ...documentListQueryOptions(shortId ?? ""),
    enabled: folder !== null,
  });
  if (folder === null) return [];
  return folderPath(list.data?.folders ?? [], folder).map((f) => ({
    label: f.name,
    search: { folder: f.id },
  }));
}

// One document, by its nine-digit id. A canvas fills the page.
export const Route = createFileRoute("/_app/organizations/$shortId/documents/$documentId")({
  staticData: { crumb: DocumentCrumb, useCrumbParents: useFolderCrumbs, fullBleed: true },
  component: DocumentPage,
});

function DocumentPage() {
  const document = useCurrentDocument();
  const org = useCurrentOrganization().data;
  usePageTitle(document.data?.name ?? "Document");
  const error = document.error;
  // A document of another organization is not found here either.
  const elsewhere =
    document.data !== undefined && org !== undefined && document.data.organization_id !== org.id;

  if (document.data === undefined || elsewhere) {
    if (error === null && !elsewhere) {
      return (
        <Center h="100%">
          <Loader size="sm" aria-label="Loading document" />
        </Center>
      );
    }
    const missing = elsewhere || (error instanceof ApiProblem && error.status === 404);
    return (
      <Box p="md">
        <Alert
          color={missing ? "yellow" : "red"}
          variant="light"
          icon={<IconAlertCircle aria-hidden />}
          maw="40rem"
        >
          {missing
            ? "There is no such document. It may be in another organization."
            : `The document could not be loaded. ${error?.message ?? ""}`}
        </Alert>
      </Box>
    );
  }

  const doc = document.data;
  if (doc.kind !== "canvas") {
    return (
      <Box p="md">
        <Alert color="gray" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          Written documents cannot be opened yet.
        </Alert>
      </Box>
    );
  }
  return <CanvasView canvas={doc} organizationArchived={org?.archived_at != null} />;
}

/** A canvas: its title top left, Edit and Archive top right. */
function CanvasView({
  canvas,
  organizationArchived,
}: {
  canvas: DocumentView;
  organizationArchived: boolean;
}) {
  const { shortId } = Route.useParams();
  const navigate = useNavigate();
  const writable = !organizationArchived;
  const archived = canvas.archived_at !== null;
  const canEdit = useCan("documentation.edit") && writable && !archived;
  const canArchive = useCan("documentation.delete") && writable;
  const [editing, setEditing] = useState(false);
  const [archiving, setArchiving] = useState(false);
  const restore = useSetDocumentsArchived();

  return (
    <Canvas id={canvas.id} label={canvas.name}>
      <div className={canvasClasses.title}>
        <Group gap="sm" wrap="nowrap">
          <CanvasTitle canvas={canvas} editable={canEdit && editing} />
          {archived && (
            <Badge color="gray" variant="light">
              Archived
            </Badge>
          )}
        </Group>
      </div>
      <Group gap="xs" className={canvasClasses.toolbar}>
        {canEdit &&
          (editing ? (
            <Button
              leftSection={<IconCheck aria-hidden size="1rem" />}
              onClick={() => {
                setEditing(false);
              }}
            >
              Done
            </Button>
          ) : (
            <Button
              variant="default"
              leftSection={<IconPencil aria-hidden size="1rem" />}
              onClick={() => {
                setEditing(true);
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
                restore.mutate({ ids: [canvas.id], restore: true });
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
      </Group>
      <ArchiveDocumentsModal
        documents={archiving ? [canvas] : null}
        onClose={() => {
          setArchiving(false);
        }}
        onArchived={() => {
          setArchiving(false);
          // Back to where it was listed.
          void navigate({
            to: "/organizations/$shortId/documents",
            params: { shortId },
            search: canvas.folder_id === null ? {} : { folder: canvas.folder_id },
          });
        }}
      />
    </Canvas>
  );
}
