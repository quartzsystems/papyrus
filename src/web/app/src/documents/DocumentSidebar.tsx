// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Anchor,
  Box,
  Button,
  Divider,
  Group,
  Loader,
  Select,
  Stack,
  Text,
  Tooltip,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconArchive,
  IconArchiveOff,
  IconEye,
  IconEyeOff,
  IconFileText,
  IconKey,
  IconPencil,
  IconPlus,
  IconX,
} from "@tabler/icons-react";
import { Link, useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { folderSearch } from "../folders/tree";
import { PageAside, useAside } from "../layout/pageAside";
import { CopyButton } from "../passwords/CopyButton";
import {
  AccessControl,
  Attachments,
  Failed,
  RailEntries,
  RelatedItems,
  SECTION_ICONS,
  Section,
} from "../passwords/PasswordSidebar";
import {
  attachmentsQueryOptions,
  organizationItemsQueryOptions,
  relatedQueryOptions,
  revealPassword,
} from "../passwords/queries";
import { useAutoHide } from "../passwords/reveal";
import classes from "../passwords/PasswordSidebar.module.css";
import {
  documentAccessQueryOptions,
  documentListQueryOptions,
  documentPasswordsQueryOptions,
  documentRevisionsQueryOptions,
  useEmbedPassword,
  useRemoveEmbeddedPassword,
  useSetDocumentsArchived,
  useUpdateDocument,
  type DocumentView,
  type EmbeddedPassword,
} from "./queries";

const DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

const PASSWORDS_ICON = {
  label: "Embedded Passwords",
  icon: <IconKey aria-hidden size="1.25rem" stroke={1.5} />,
};

/**
 * Beside a written document: Edit and Archive, its attachments, the
 * passwords it shows, related items, revisions, and who can see it.
 */
export function DocumentSidebar({
  organization,
  organizationName,
  document: doc,
  canEdit,
  canArchive,
  editing,
  revision,
}: {
  /** The organization's short id. */
  organization: string;
  organizationName: string;
  document: DocumentView;
  /** Whether the reader may change it now. */
  canEdit: boolean;
  canArchive: boolean;
  editing: boolean;
  /** The revision the page shows, if not the published text. */
  revision?: number;
}) {
  const aside = useAside();
  const archived = doc.archived_at !== null;
  const archive = useSetDocumentsArchived();
  const navigate = useNavigate();
  const params = { shortId: organization, documentId: String(doc.short_id) };
  const folders = useQuery({
    ...documentListQueryOptions(organization),
    enabled: doc.folder_id !== null,
  }).data?.folders;
  const folder = folders?.find((f) => f.id === doc.folder_id);

  if (aside.collapsed) {
    return (
      <PageAside label="Document sidebar">
        <Rail document={doc.id} onOpen={aside.expand} />
      </PageAside>
    );
  }
  return (
    <PageAside label="Document sidebar">
      <Stack gap="md" p="md" pt="lg">
        <Group gap="xs">
          {canEdit && (
            <Button
              variant={editing ? "filled" : "default"}
              leftSection={<IconPencil aria-hidden size="1rem" />}
              aria-current={editing ? "page" : undefined}
              renderRoot={(props) => (
                <Link
                  to="/organizations/$shortId/documents/$documentId"
                  params={params}
                  search={{ mode: "edit" }}
                  {...props}
                />
              )}
            >
              Edit
            </Button>
          )}
          {canArchive && (
            <Button
              variant="default"
              color={archived ? undefined : "red"}
              loading={archive.isPending}
              leftSection={
                archived ? (
                  <IconArchiveOff aria-hidden size="1rem" />
                ) : (
                  <IconArchive aria-hidden size="1rem" />
                )
              }
              onClick={() => {
                archive.mutate(
                  { ids: [doc.id], restore: archived },
                  {
                    onSuccess: () => {
                      if (!archived) {
                        void navigate({
                          to: "/organizations/$shortId/documents",
                          params: { shortId: organization },
                          search: folder === undefined ? {} : folderSearch(folder),
                        });
                      }
                    },
                  },
                );
              }}
            >
              {archived ? "Restore" : "Archive"}
            </Button>
          )}
        </Group>
        {archive.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {archive.error.message}
          </Alert>
        )}
        <Divider />
        <Section title="Attachments" icon={SECTION_ICONS.attachments.icon}>
          <Attachments owner={{ document: doc.id }} writable={canEdit} />
        </Section>
        <Divider />
        <Section title="Embedded Passwords" icon={PASSWORDS_ICON.icon}>
          <EmbeddedPasswords organization={organization} document={doc.id} writable={canEdit} />
        </Section>
        <Divider />
        <Section title="Related Items" icon={SECTION_ICONS.related.icon}>
          <RelatedItems
            organization={organization}
            owner={{ document: doc.id }}
            self={`document:${doc.id}`}
            writable={canEdit}
          />
        </Section>
        <Divider />
        <Section title="Revisions" icon={SECTION_ICONS.revisions.icon}>
          <Revisions organization={organization} document={doc} revision={revision} />
        </Section>
        <Divider />
        <Section title="Security" icon={SECTION_ICONS.security.icon} defaultOpened={false}>
          <Security
            organization={organization}
            organizationName={organizationName}
            document={doc}
            writable={canEdit}
          />
        </Section>
      </Stack>
    </PageAside>
  );
}

function Rail({ document, onOpen }: { document: string; onOpen: () => void }) {
  const attachments = useQuery(attachmentsQueryOptions({ document })).data?.length;
  const passwords = useQuery(documentPasswordsQueryOptions(document)).data?.length;
  const related = useQuery(relatedQueryOptions({ document })).data?.length;
  const revisions = useQuery(documentRevisionsQueryOptions(document)).data?.length;
  return (
    <RailEntries
      entries={[
        { ...SECTION_ICONS.attachments, count: attachments ?? 0 },
        { ...PASSWORDS_ICON, count: passwords ?? 0 },
        { ...SECTION_ICONS.related, count: related ?? 0 },
        { ...SECTION_ICONS.revisions, count: revisions ?? 0 },
        SECTION_ICONS.security,
      ]}
      onOpen={onOpen}
    />
  );
}

/** The passwords the document shows: each to copy, or reveal, where allowed. */
function EmbeddedPasswords({
  organization,
  document,
  writable,
}: {
  organization: string;
  document: string;
  writable: boolean;
}) {
  const list = useQuery(documentPasswordsQueryOptions(document));
  const remove = useRemoveEmbeddedPassword(document);
  if (list.error !== null) return <Failed what="The passwords" error={list.error} />;
  if (list.data === undefined) return <Loader size="xs" aria-label="Loading passwords" />;
  return (
    <Stack gap="sm">
      {list.data.length === 0 && (
        <Text size="xs" c="dimmed">
          No passwords
        </Text>
      )}
      {list.data.length > 0 && (
        <Stack gap="xs" component="ul" style={{ listStyle: "none", padding: 0, margin: 0 }}>
          {list.data.map((p) => (
            <EmbeddedRow
              key={p.id}
              organization={organization}
              password={p}
              removing={remove.isPending && remove.variables === p.id}
              onRemove={
                writable
                  ? () => {
                      remove.mutate(p.id);
                    }
                  : undefined
              }
            />
          ))}
        </Stack>
      )}
      {remove.isError && (
        <Text size="sm" c="red">
          {remove.error.message}
        </Text>
      )}
      {writable && (
        <AddPassword
          organization={organization}
          document={document}
          shown={new Set(list.data.map((p) => p.id))}
        />
      )}
    </Stack>
  );
}

function EmbeddedRow({
  organization,
  password: p,
  removing,
  onRemove,
}: {
  organization: string;
  password: EmbeddedPassword;
  removing: boolean;
  onRemove?: () => void;
}) {
  const [shown, setShown] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useAutoHide(shown !== null, () => {
    setShown(null);
  });
  return (
    <li>
      <div className={classes.row}>
        <IconKey aria-hidden size="1rem" stroke={1.5} />
        <div className={classes.rowMain}>
          <Anchor
            size="sm"
            truncate
            display="block"
            c={p.archived ? "dimmed" : undefined}
            renderRoot={(props) => (
              <Link
                to="/organizations/$shortId/passwords/$passwordId"
                params={{ shortId: organization, passwordId: String(p.short_id) }}
                {...props}
              />
            )}
          >
            {p.name}
            {p.archived ? " (archived)" : ""}
          </Anchor>
        </div>
        {onRemove !== undefined && (
          <ActionIcon
            variant="subtle"
            color="gray"
            size="sm"
            aria-label={`Remove ${p.name} from the document`}
            loading={removing}
            onClick={onRemove}
          >
            <IconX aria-hidden size="0.875rem" />
          </ActionIcon>
        )}
      </div>
      {p.username !== "" && (
        <Group gap={4} wrap="nowrap" pl="lg">
          <Text size="xs" c="dimmed" truncate style={{ flex: 1 }}>
            {p.username}
          </Text>
          <CopyButton label={`Copy username of ${p.name}`} value={() => p.username} />
        </Group>
      )}
      {/* The server lists only passwords the reader may reveal. */}
      {p.has_password && (
        <Group gap={4} wrap="nowrap" pl="lg">
          <Text size="xs" ff="monospace" truncate style={{ flex: 1 }} aria-live="polite">
            {shown ?? "••••••••"}
          </Text>
          <Tooltip label={shown === null ? "Reveal" : "Hide"} openDelay={400}>
            <ActionIcon
              variant="subtle"
              color="gray"
              aria-label={shown === null ? `Reveal ${p.name}` : `Hide ${p.name}`}
              onClick={() => {
                if (shown !== null) {
                  setShown(null);
                  return;
                }
                setFailed(null);
                revealPassword(p.id).then(setShown, (e: unknown) => {
                  setFailed(e instanceof Error ? e.message : "The password could not be revealed.");
                });
              }}
            >
              {shown === null ? (
                <IconEye aria-hidden size="1rem" />
              ) : (
                <IconEyeOff aria-hidden size="1rem" />
              )}
            </ActionIcon>
          </Tooltip>
          <CopyButton
            label={`Copy password of ${p.name}`}
            value={() => shown ?? revealPassword(p.id)}
            secret
          />
        </Group>
      )}
      {failed !== null && (
        <Text size="xs" c="red" pl="lg">
          {failed}
        </Text>
      )}
    </li>
  );
}

/** Add Password, and the search it opens over the organization's passwords. */
function AddPassword({
  organization,
  document,
  shown,
}: {
  organization: string;
  document: string;
  shown: ReadonlySet<string>;
}) {
  const [adding, setAdding] = useState(false);
  const embed = useEmbedPassword(document);
  const items = useQuery({ ...organizationItemsQueryOptions(organization), enabled: adding });
  const choices = (items.data ?? [])
    .filter((i) => i.item_type === "password" && !i.archived && !shown.has(i.item_id))
    .map((i) => ({
      value: i.item_id,
      label: i.detail === "" ? i.name : `${i.name} (${i.detail})`,
    }));
  if (!adding) {
    return (
      <Box>
        <Button
          variant="subtle"
          size="compact-sm"
          leftSection={<IconPlus aria-hidden size="0.875rem" />}
          onClick={() => {
            setAdding(true);
          }}
        >
          Add Password
        </Button>
      </Box>
    );
  }
  return (
    <Stack gap={4}>
      <Group gap="xs" wrap="nowrap" align="flex-end">
        <Select
          style={{ flex: 1 }}
          label="Password"
          placeholder={items.isPending ? "Loading…" : "Search this organization"}
          data={choices}
          searchable
          autoFocus
          nothingFoundMessage="No other passwords"
          value={null}
          disabled={embed.isPending}
          onChange={(value) => {
            if (value === null) return;
            embed.mutate(value, {
              onSuccess: () => {
                setAdding(false);
              },
            });
          }}
        />
        <Button
          variant="default"
          onClick={() => {
            setAdding(false);
          }}
        >
          Cancel
        </Button>
      </Group>
      {embed.isError && (
        <Text size="sm" c="red">
          {embed.error.message}
        </Text>
      )}
    </Stack>
  );
}

function Revisions({
  organization,
  document: doc,
  revision,
}: {
  organization: string;
  document: DocumentView;
  revision?: number;
}) {
  const revisions = useQuery(documentRevisionsQueryOptions(doc.id));
  if (revisions.error !== null) return <Failed what="The revisions" error={revisions.error} />;
  if (revisions.data === undefined) return <Loader size="xs" aria-label="Loading revisions" />;
  if (revisions.data.length === 0) {
    return (
      <Text size="xs" c="dimmed">
        Not published yet
      </Text>
    );
  }
  const latest = revisions.data[0]?.version;
  return (
    <Stack gap={4} component="ol" style={{ listStyle: "none", padding: 0, margin: 0 }}>
      {revisions.data.map((r) => {
        const live = r.version === latest;
        const current = revision === undefined ? live : r.version === revision;
        return (
          <li key={r.version} className={classes.row}>
            <IconFileText aria-hidden size="1rem" stroke={1.5} />
            <div className={classes.rowMain}>
              <Anchor
                size="sm"
                className={current ? classes.current : undefined}
                aria-current={current ? "page" : undefined}
                renderRoot={(props) => (
                  <Link
                    to="/organizations/$shortId/documents/$documentId"
                    params={{ shortId: organization, documentId: String(doc.short_id) }}
                    search={live ? {} : { revision: r.version }}
                    {...props}
                  />
                )}
              >
                {DATE.format(new Date(r.created_at))}
              </Anchor>
              {live && (
                <Text span size="xs" c="dimmed" ml="xs">
                  Live
                </Text>
              )}
            </div>
            {r.created_by_name !== null && (
              <Text size="xs" c="dimmed" truncate>
                {r.created_by_name}
              </Text>
            )}
          </li>
        );
      })}
    </Stack>
  );
}

function Security({
  organization,
  organizationName,
  document: doc,
  writable,
}: {
  organization: string;
  organizationName: string;
  document: DocumentView;
  writable: boolean;
}) {
  const access = useQuery(documentAccessQueryOptions(doc.id));
  const update = useUpdateDocument(doc.id);
  if (access.error !== null) return <Failed what="Who can access it" error={access.error} />;
  if (access.data === undefined) return <Loader size="xs" aria-label="Loading access" />;
  const a = access.data;
  return (
    <AccessControl
      key={[a.access, ...a.access_user_ids, ...a.access_group_ids].join()}
      noun="document"
      organization={organization}
      organizationName={organizationName}
      current={{
        access: a.access,
        userIds: a.access_user_ids,
        groupIds: a.access_group_ids,
        createdBy: doc.created_by,
      }}
      writable={writable}
      pending={update.isPending}
      error={update.error}
      onSave={(body) => {
        update.mutate(body);
      }}
    />
  );
}
