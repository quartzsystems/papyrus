// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Badge, Box, Center, Group, Loader } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useParams } from "@tanstack/react-router";
import { useState } from "react";
import { ApiProblem } from "../../../../../api/problem";
import { Canvas, canvasClasses } from "../../../../../canvas/Canvas";
import { CanvasTitle } from "../../../../../canvas/CanvasTitle";
import { CanvasEditor } from "../../../../../canvas/CanvasEditor";
import { canvasQueryOptions } from "../../../../../canvas/queries";
import { usePageTitle } from "../../../../../components/usePageTitle";
import { DocumentActions, useDocumentRights } from "../../../../../documents/DocumentActions";
import { DocumentSidebar } from "../../../../../documents/DocumentSidebar";
import { WrittenDocument } from "../../../../../documents/WrittenDocument";
import { FileView } from "../../../../../documents/FileView";
import {
  documentListQueryOptions,
  documentQueryOptions,
  type DocumentView,
} from "../../../../../documents/queries";
import { folderPath, folderSearch } from "../../../../../folders/tree";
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
    search: folderSearch(f),
  }));
}

interface DocumentSearch {
  /** A written document being edited, or its draft previewed. */
  mode?: "edit" | "preview";
  /** A revision to show instead of the published text. */
  revision?: number;
}

// One document, by its nine-digit id. A canvas, or an uploaded file, fills the
// page; a written document is read, or edited, beside its sidebar.
export const Route = createFileRoute("/_app/organizations/$shortId/documents/$documentId")({
  staticData: { crumb: DocumentCrumb, useCrumbParents: useFolderCrumbs, fullBleed: true },
  validateSearch: (search: Record<string, unknown>): DocumentSearch => {
    const out: DocumentSearch = {};
    if (search.mode === "edit" || search.mode === "preview") out.mode = search.mode;
    const r = Number(search.revision);
    if (Number.isInteger(r) && r >= 1) out.revision = r;
    return out;
  },
  component: DocumentPage,
});

function DocumentPage() {
  const { shortId } = Route.useParams();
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
  const organizationArchived = org?.archived_at != null;
  if (doc.kind === "file") {
    return (
      <FileView
        organization={shortId}
        document={doc}
        organizationArchived={organizationArchived}
      />
    );
  }
  if (doc.kind !== "canvas") {
    return (
      <Written
        document={doc}
        organizationName={org?.name ?? "this organization"}
        organizationArchived={organizationArchived}
      />
    );
  }
  return <CanvasView canvas={doc} organizationArchived={organizationArchived} />;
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
  const { canEdit, canArchive } = useDocumentRights(canvas, organizationArchived);
  const [editing, setEditing] = useState(false);
  const content = useQuery(canvasQueryOptions(canvas.id));

  const chrome = (
    <>
      <div className={canvasClasses.title}>
        <Group gap="sm" wrap="nowrap">
          <CanvasTitle canvas={canvas} editable={canEdit && editing} />
          {canvas.archived_at !== null && (
            <Badge color="gray" variant="light">
              Archived
            </Badge>
          )}
        </Group>
      </div>
      <DocumentActions
        organization={shortId}
        document={canvas}
        // Editable once what it holds has loaded, and if the server allows.
        canEdit={canEdit && content.data?.editable === true}
        canArchive={canArchive}
        editing={editing}
        onEditing={setEditing}
        className={canvasClasses.toolbar}
      />
    </>
  );
  // What it holds loads apart; until then, the empty canvas.
  if (content.data === undefined) {
    return (
      <Canvas id={canvas.id} label={canvas.name}>
        {chrome}
      </Canvas>
    );
  }
  return (
    <CanvasEditor
      documentId={canvas.id}
      label={canvas.name}
      initial={content.data.nodes}
      editing={editing && canEdit}
    >
      {chrome}
    </CanvasEditor>
  );
}

/** A written document and its sidebar. */
function Written({
  document: doc,
  organizationName,
  organizationArchived,
}: {
  document: DocumentView;
  organizationName: string;
  organizationArchived: boolean;
}) {
  const { shortId } = Route.useParams();
  const { mode, revision } = Route.useSearch();
  const { canEdit, canArchive } = useDocumentRights(doc, organizationArchived);
  return (
    <>
      <WrittenDocument
        organization={shortId}
        document={doc}
        canEdit={canEdit}
        mode={mode ?? "view"}
        revision={revision}
      />
      <DocumentSidebar
        organization={shortId}
        organizationName={organizationName}
        document={doc}
        canEdit={canEdit}
        canArchive={canArchive}
        editing={mode !== undefined}
        revision={revision}
      />
    </>
  );
}
