// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Badge, Button, Center, Group, Loader, Text } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle, IconDownload } from "@tabler/icons-react";
import { lazy, Suspense, useMemo, useState } from "react";
import { CanvasTitle } from "../canvas/CanvasTitle";
import { DocumentActions, useDocumentRights } from "./DocumentActions";
import classes from "./FileView.module.css";
import { documentFileQueryOptions, type DocumentView } from "./queries";

const PdfView = lazy(() => import("./PdfView"));

/** An uploaded file: its title and buttons above, the file below. */
export function FileView({
  organization,
  document,
  organizationArchived,
}: {
  organization: string;
  document: DocumentView;
  organizationArchived: boolean;
}) {
  const rights = useDocumentRights(document, organizationArchived);
  const [editing, setEditing] = useState(false);
  const file = document.file;
  // A PDF is shown as it is: there is nothing of it to edit here.
  const canEdit = rights.canEdit && file?.file_type !== "pdf";
  const { canArchive } = rights;

  return (
    <div className={classes.page}>
      <div className={classes.header}>
        <Group gap="sm" wrap="nowrap" miw={0}>
          <CanvasTitle canvas={document} editable={canEdit && editing} />
          {document.archived_at !== null && (
            <Badge color="gray" variant="light">
              Archived
            </Badge>
          )}
        </Group>
        <DocumentActions
          organization={organization}
          document={document}
          canEdit={canEdit}
          canArchive={canArchive}
          editing={editing}
          onEditing={setEditing}
        >
          {file !== null && (
            <Button
              component="a"
              href={file.url}
              download={file.name}
              variant="default"
              leftSection={<IconDownload aria-hidden size="1rem" />}
            >
              Download
            </Button>
          )}
        </DocumentActions>
      </div>
      <div className={classes.body}>
        {file !== null && <FileContents document={document} />}
      </div>
    </div>
  );
}

function Loading() {
  return (
    <Center py="xl">
      <Loader size="sm" aria-label="Loading file" />
    </Center>
  );
}

function FileContents({ document }: { document: DocumentView }) {
  const contents = useQuery(documentFileQueryOptions(document.id));
  if (contents.isPending) return <Loading />;
  if (contents.isError) {
    return (
      <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem" mx="md">
        The file could not be loaded. {contents.error.message}
      </Alert>
    );
  }
  if (document.file?.file_type === "pdf") {
    return (
      <Suspense fallback={<Loading />}>
        <PdfView data={contents.data} label={document.name} />
      </Suspense>
    );
  }
  return <TextFile data={contents.data} label={document.name} />;
}

/** A text file at its own size, as it was written; shown as text, never as markup. */
function TextFile({ data, label }: { data: ArrayBuffer; label: string }) {
  const text = useMemo(() => new TextDecoder().decode(data), [data]);
  return (
    <Text component="pre" ff="monospace" size="sm" className={classes.text} aria-label={label}>
      {text}
    </Text>
  );
}
