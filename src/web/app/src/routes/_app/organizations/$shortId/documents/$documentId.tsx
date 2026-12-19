// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Box, Center, Loader } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useParams } from "@tanstack/react-router";
import { ApiProblem } from "../../../../../api/problem";
import { useCan } from "../../../../../auth/guards";
import { Canvas, canvasClasses } from "../../../../../canvas/Canvas";
import { CanvasTitle } from "../../../../../canvas/CanvasTitle";
import { usePageTitle } from "../../../../../components/usePageTitle";
import { documentQueryOptions } from "../../../../../documents/queries";
import { useCurrentOrganization } from "../../../../../organizations/OrganizationPage";

function useCurrentDocument() {
  const { documentId } = useParams({ strict: false });
  return useQuery(documentQueryOptions(documentId ?? ""));
}

function DocumentCrumb(): string {
  return useCurrentDocument().data?.name ?? "Document";
}

// One document, by its nine-digit id. A canvas fills the page.
export const Route = createFileRoute("/_app/organizations/$shortId/documents/$documentId")({
  staticData: { crumb: DocumentCrumb, fullBleed: true },
  component: DocumentPage,
});

function DocumentPage() {
  const document = useCurrentDocument();
  const org = useCurrentOrganization().data;
  const canEdit = useCan("documentation.edit");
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
  const editable =
    canEdit && doc.archived_at === null && org !== undefined && org.archived_at === null;
  return (
    <Canvas label={doc.name}>
      <div className={canvasClasses.title}>
        <CanvasTitle canvas={doc} editable={editable} />
      </div>
    </Canvas>
  );
}
