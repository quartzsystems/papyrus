// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Anchor,
  Badge,
  Box,
  Button,
  Center,
  Group,
  Loader,
  Modal,
  Stack,
  Tabs,
  Text,
  TextInput,
  Title,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconCheck,
  IconEye,
  IconPencil,
  IconSend,
  IconTrash,
} from "@tabler/icons-react";
import { useNavigate } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { ApiProblem } from "../api/problem";
import { DocumentEditor, type EditorHandle, type SaveState } from "./editor/DocumentEditor";
import { MarkdownView } from "./markdown/MarkdownView";
import {
  documentContentQueryOptions,
  documentRevisionQueryOptions,
  useDiscardDraft,
  usePublishDocument,
  useRenameDocument,
  useRestoreDocumentRevision,
  type DocumentContent,
  type DocumentView,
} from "./queries";
import classes from "./WrittenDocument.module.css";

const WHEN = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const TIME = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });

export type DocumentMode = "view" | "edit" | "preview";

/**
 * A written document: what is published, to read; or, for those who may
 * change it, its draft to edit and preview, and publish.
 */
export function WrittenDocument({
  organization,
  document: doc,
  canEdit,
  mode,
  revision,
}: {
  /** The organization's short id. */
  organization: string;
  document: DocumentView;
  canEdit: boolean;
  mode: DocumentMode;
  /** A revision to show instead of the published text. */
  revision?: number;
}) {
  const content = useQuery(documentContentQueryOptions(doc.id));
  const navigate = useNavigate();
  const go = (next: { mode?: "edit" | "preview"; revision?: number }) =>
    navigate({
      to: "/organizations/$shortId/documents/$documentId",
      params: { shortId: organization, documentId: String(doc.short_id) },
      search: next,
    });

  if (content.error !== null) {
    return (
      <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
        The document could not be loaded. {content.error.message}
      </Alert>
    );
  }
  if (content.data === undefined) {
    return (
      <Center py="xl">
        <Loader size="sm" aria-label="Loading document" />
      </Center>
    );
  }
  const editing = mode !== "view" && canEdit && content.data.editable;
  if (editing) {
    return (
      <Editing
        organization={organization}
        document={doc}
        content={content.data}
        mode={mode === "preview" ? "preview" : "edit"}
        onMode={(m) => void go({ mode: m })}
        onDone={() => void go({})}
      />
    );
  }
  return (
    <Reading
      document={doc}
      content={content.data}
      canEdit={canEdit && content.data.editable}
      revision={revision}
      onEdit={() => void go({ mode: "edit" })}
      onPublished={() => void go({})}
      onRestored={() => void go({ mode: "edit" })}
    />
  );
}

function Heading({ document: doc }: { document: DocumentView }) {
  return (
    <Group gap="sm" wrap="nowrap" align="center">
      <Title order={1} fz="h2" className={classes.title}>
        {doc.name}
      </Title>
      {doc.status !== null && (
        <Badge color={doc.status.color} variant="light">
          {doc.status.name}
        </Badge>
      )}
      {doc.archived_at !== null && (
        <Badge color="gray" variant="light">
          Archived
        </Badge>
      )}
    </Group>
  );
}

/** "Published Dec 19, 2026, 12:04 by Ann Admin". */
function published(content: DocumentContent): string {
  if (content.published_at === null) return "Not published yet";
  const by = content.published_by_name === null ? "" : ` by ${content.published_by_name}`;
  return `Published ${WHEN.format(new Date(content.published_at))}${by}`;
}

function Reading({
  document: doc,
  content,
  canEdit,
  revision,
  onEdit,
  onRestored,
}: {
  document: DocumentView;
  content: DocumentContent;
  canEdit: boolean;
  revision?: number;
  onEdit: () => void;
  onPublished: () => void;
  onRestored: () => void;
}) {
  return (
    <Stack gap="lg" className={classes.page}>
      <Stack gap={4}>
        <Heading document={doc} />
        <Text size="sm" c="dimmed">
          {published(content)}
          {canEdit && content.draft !== null && " · A draft is being edited"}
        </Text>
      </Stack>
      {revision === undefined ? (
        content.content === "" ? (
          <Stack gap="sm" align="flex-start">
            <Text c="dimmed">
              {content.published_at === null
                ? "Nothing is published in this document yet."
                : "This document is empty."}
            </Text>
            {canEdit && (
              <Button leftSection={<IconPencil aria-hidden size="1rem" />} onClick={onEdit}>
                {content.draft === null ? "Start Writing" : "Continue Editing"}
              </Button>
            )}
          </Stack>
        ) : (
          <MarkdownView source={content.content} label={doc.name} />
        )
      ) : (
        <Revision
          document={doc}
          version={revision}
          canEdit={canEdit}
          onRestored={onRestored}
        />
      )}
    </Stack>
  );
}

/** A published revision, with a way to put it back into the draft. */
function Revision({
  document: doc,
  version,
  canEdit,
  onRestored,
}: {
  document: DocumentView;
  version: number;
  canEdit: boolean;
  onRestored: () => void;
}) {
  const revision = useQuery(documentRevisionQueryOptions(doc.id, version));
  const restore = useRestoreDocumentRevision(doc.id);
  if (revision.error !== null) {
    const missing = revision.error instanceof ApiProblem && revision.error.status === 404;
    return (
      <Alert color={missing ? "yellow" : "red"} variant="light" icon={<IconAlertCircle aria-hidden />}>
        {missing
          ? "This document has no such revision."
          : `The revision could not be loaded. ${revision.error.message}`}
      </Alert>
    );
  }
  if (revision.data === undefined) {
    return <Loader size="sm" aria-label="Loading revision" />;
  }
  const r = revision.data;
  return (
    <Stack gap="lg">
      <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />}>
        You are viewing revision {r.version}, published {WHEN.format(new Date(r.created_at))}
        {r.created_by_name === null ? "" : ` by ${r.created_by_name}`}.{" "}
        {canEdit && (
          <Anchor
            component="button"
            type="button"
            fw={600}
            inherit
            disabled={restore.isPending}
            onClick={() => {
              restore.mutate(version, { onSuccess: onRestored });
            }}
          >
            Put this revision in the draft.
          </Anchor>
        )}
      </Alert>
      {restore.isError && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          {restore.error.message}
        </Alert>
      )}
      <MarkdownView source={r.content} label={`${r.name}, revision ${String(r.version)}`} />
    </Stack>
  );
}

/** The Edit and Preview tabs, with the draft's state and Publish. */
function Editing({
  organization,
  document: doc,
  content,
  mode,
  onMode,
  onDone,
}: {
  organization: string;
  document: DocumentView;
  content: DocumentContent;
  mode: "edit" | "preview";
  onMode: (mode: "edit" | "preview") => void;
  onDone: () => void;
}) {
  const editor = useRef<EditorHandle>(null);
  const [saveState, setSaveState] = useState<SaveState>({
    state: "saved",
    at: content.draft_saved_at,
  });
  const publish = usePublishDocument(doc.id);
  const discard = useDiscardDraft(doc.id);
  const [discarding, setDiscarding] = useState(false);
  const [publishFailed, setPublishFailed] = useState<string | null>(null);
  const flush = async () => {
    try {
      await editor.current?.flush();
      return true;
    } catch {
      return false;
    }
  };
  const hasDraft = content.draft !== null || saveState.state !== "saved";
  const canPublish = hasDraft || content.published_at === null;

  return (
    <Stack gap="md" className={classes.page}>
      <Group justify="space-between" align="flex-start" gap="md">
        <NameField document={doc} />
        <Group gap="sm" wrap="nowrap">
          <SaveStatus state={saveState} hasDraft={content.draft !== null} />
          {content.draft !== null && (
            <Button
              variant="default"
              color="red"
              leftSection={<IconTrash aria-hidden size="1rem" />}
              onClick={() => {
                setDiscarding(true);
              }}
            >
              Discard Draft
            </Button>
          )}
          <Button
            variant="default"
            leftSection={<IconCheck aria-hidden size="1rem" />}
            onClick={() => {
              void flush().then((ok) => {
                if (ok) onDone();
              });
            }}
          >
            Done
          </Button>
          <Button
            leftSection={<IconSend aria-hidden size="1rem" />}
            loading={publish.isPending}
            disabled={!canPublish}
            onClick={() => {
              setPublishFailed(null);
              void flush().then((ok) => {
                if (!ok) return;
                publish.mutate(undefined, {
                  onSuccess: onDone,
                  onError: (e) => {
                    setPublishFailed(e.message);
                  },
                });
              });
            }}
          >
            Publish
          </Button>
        </Group>
      </Group>
      {publishFailed !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          {publishFailed}
        </Alert>
      )}
      <Tabs
        value={mode}
        onChange={(v) => {
          if (v === "preview") {
            void flush().then(() => {
              onMode("preview");
            });
          } else if (v === "edit") {
            onMode("edit");
          }
        }}
      >
        <Tabs.List>
          <Tabs.Tab value="edit" leftSection={<IconPencil aria-hidden size="1rem" />}>
            Edit
          </Tabs.Tab>
          <Tabs.Tab value="preview" leftSection={<IconEye aria-hidden size="1rem" />}>
            Preview
          </Tabs.Tab>
        </Tabs.List>
        <Tabs.Panel value="edit" pt="md" keepMounted>
          <DocumentEditor
            key={doc.id}
            organization={organization}
            document={doc.id}
            content={content}
            onSaveState={setSaveState}
            handle={editor}
          />
        </Tabs.Panel>
        <Tabs.Panel value="preview" pt="md">
          <Box className={classes.previewPanel}>
            <Stack gap="lg">
              <Heading document={doc} />
              {(content.draft ?? content.content) === "" ? (
                <Text c="dimmed">Nothing written yet.</Text>
              ) : (
                <MarkdownView source={content.draft ?? content.content} label="Preview" />
              )}
            </Stack>
          </Box>
        </Tabs.Panel>
      </Tabs>
      <Modal
        opened={discarding}
        onClose={() => {
          setDiscarding(false);
        }}
        title="Discard Draft"
      >
        <Stack gap="md">
          <Text size="sm">
            Throw away the changes not yet published? The published text stays as it is.
          </Text>
          {discard.isError && (
            <Text size="sm" c="red">
              {discard.error.message}
            </Text>
          )}
          <Group justify="flex-end" gap="sm">
            <Button
              variant="default"
              onClick={() => {
                setDiscarding(false);
              }}
            >
              Cancel
            </Button>
            <Button
              color="red"
              loading={discard.isPending}
              onClick={() => {
                void flush().then(() => {
                  discard.mutate(undefined, {
                    onSuccess: () => {
                      setDiscarding(false);
                      setSaveState({ state: "saved", at: null });
                    },
                  });
                });
              }}
            >
              Discard
            </Button>
          </Group>
        </Stack>
      </Modal>
    </Stack>
  );
}

/** The document's name, saved when it is left. */
function NameField({ document: doc }: { document: DocumentView }) {
  const rename = useRenameDocument();
  const [name, setName] = useState(doc.name);
  const commit = () => {
    const next = name.trim();
    if (next === "" || next === doc.name) {
      setName(doc.name);
      return;
    }
    rename.mutate({ id: doc.id, name: next });
  };
  return (
    <TextInput
      aria-label="Document title"
      placeholder="Document title"
      size="md"
      className={classes.nameField}
      value={name}
      error={rename.isError ? rename.error.message : undefined}
      onChange={(e) => {
        setName(e.currentTarget.value);
      }}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
        if (e.key === "Escape") {
          setName(doc.name);
          e.currentTarget.blur();
        }
      }}
    />
  );
}

function SaveStatus({ state, hasDraft }: { state: SaveState; hasDraft: boolean }) {
  let text: string;
  let color = "dimmed";
  switch (state.state) {
    case "pending":
      text = "Unsaved changes";
      break;
    case "saving":
      text = "Saving draft…";
      break;
    case "failed":
      text = `Not saved: ${state.message}`;
      color = "red";
      break;
    default:
      text =
        hasDraft && state.at !== null
          ? `Draft saved ${TIME.format(new Date(state.at))}`
          : hasDraft
            ? "Draft saved"
            : "No changes";
  }
  return (
    <Text size="sm" c={color} role="status" className={classes.saveStatus}>
      {text}
    </Text>
  );
}
