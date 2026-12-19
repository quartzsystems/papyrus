// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Anchor,
  Badge,
  Box,
  Button,
  Collapse,
  Divider,
  Group,
  Loader,
  Modal,
  MultiSelect,
  Radio,
  Select,
  Stack,
  Text,
  Tooltip,
  UnstyledButton,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import {
  IconAlertCircle,
  IconArchive,
  IconArchiveOff,
  IconChevronDown,
  IconChevronRight,
  IconClock,
  IconDownload,
  IconInfoCircle,
  IconKey,
  IconFileText,
  IconMapPin,
  IconPaperclip,
  IconPencil,
  IconPlus,
  IconShieldHalfFilled,
  IconTags,
  IconX,
} from "@tabler/icons-react";
import { Link, useMatch, useNavigate } from "@tanstack/react-router";
import { useRef, useState, type DragEvent, type ReactNode } from "react";
import { useCan, useCurrentUser } from "../auth/guards";
import { PageAside, useAside } from "../layout/pageAside";
import {
  MAX_ATTACHMENT_BYTES,
  accessOptionsQueryOptions,
  attachmentsQueryOptions,
  organizationItemsQueryOptions,
  relatedQueryOptions,
  revisionsQueryOptions,
  useAddRelated,
  useDeleteAttachment,
  useRemoveRelated,
  useSetArchived,
  useUpdatePassword,
  useUploadAttachments,
  type AccessLevel,
  type Attachment,
  type ItemKind,
  type ItemOwner,
  type OrganizationItem,
  type PasswordDetail,
  type RelatedItem,
} from "./queries";
import classes from "./PasswordSidebar.module.css";

const DATE = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
});
const SIZE = new Intl.NumberFormat(undefined, { maximumFractionDigits: 1 });

/** "512 KB", "3.2 MB". */
export function formatBytes(n: number): string {
  if (n < 1024) return `${String(n)} B`;
  const units = ["KB", "MB", "GB"];
  let value = n / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${SIZE.format(value)} ${units[unit] ?? "GB"}`;
}

interface Props {
  /** The organization's short id. */
  organization: string;
  organizationName: string;
  /** The live password. */
  password: PasswordDetail;
  /** The version the page shows, if not the live one. */
  version?: number;
}

/**
 * Beside a password's page and its edit page: Edit and Archive, its
 * attachments, related items, saved versions, and who can access it.
 */
export function PasswordSidebar({
  organization,
  organizationName,
  password: p,
  version,
}: Props) {
  const canEdit = useCan("documentation.edit");
  const canArchive = useCan("documentation.delete");
  const archived = p.archived_at !== null;
  const editing =
    useMatch({
      from: "/_app/organizations/$shortId/passwords/$passwordId/edit",
      shouldThrow: false,
    }) !== undefined;
  const archive = useSetArchived();
  const navigate = useNavigate();
  const params = { shortId: organization, passwordId: String(p.short_id) };
  const writable = canEdit && !archived;
  const aside = useAside();

  if (aside.collapsed) {
    return (
      <PageAside label="Password sidebar">
        <Rail password={p.id} onOpen={aside.expand} />
      </PageAside>
    );
  }
  return (
    <PageAside label="Password sidebar">
      <Stack gap="md" p="md" pt="lg">
        <Group gap="xs">
          {canEdit && !archived && (
            <Button
              variant={editing ? "filled" : "default"}
              leftSection={<IconPencil aria-hidden size="1rem" />}
              aria-current={editing ? "page" : undefined}
              renderRoot={(props) => (
                <Link
                  to="/organizations/$shortId/passwords/$passwordId/edit"
                  params={params}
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
              // Archiving hovers red, as the tables' Archive does.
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
                  { ids: [p.id], restore: archived },
                  {
                    onSuccess: () => {
                      if (!archived) {
                        void navigate({
                          to: "/organizations/$shortId/passwords",
                          params: { shortId: organization },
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
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {archive.error.message}
          </Alert>
        )}
        <Divider />
        <Section
          title="Attachments"
          icon={<IconPaperclip aria-hidden size="1.25rem" stroke={1.5} />}
        >
          <Attachments owner={p.id} writable={writable} />
        </Section>
        <Divider />
        <Section
          title="Related Items"
          icon={<IconTags aria-hidden size="1.25rem" stroke={1.5} />}
        >
          <RelatedItems
            organization={organization}
            owner={p.id}
            self={`password:${p.id}`}
            writable={writable}
          />
        </Section>
        <Divider />
        <Section
          title="Revisions"
          icon={<IconClock aria-hidden size="1.25rem" stroke={1.5} />}
        >
          <Revisions
            organization={organization}
            password={p}
            version={version}
          />
        </Section>
        <Divider />
        <Section
          title="Security"
          icon={
            <IconShieldHalfFilled aria-hidden size="1.25rem" stroke={1.5} />
          }
          defaultOpened={false}
        >
          <Security
            key={[p.access, ...p.access_user_ids, ...p.access_group_ids].join()}
            organization={organization}
            organizationName={organizationName}
            password={p}
            writable={writable}
          />
        </Section>
      </Stack>
    </PageAside>
  );
}

/** What a password being created will have once it is saved. */
export interface Pending {
  files: File[];
  related: OrganizationItem[];
}

/**
 * The sidebar of a password being created: the same sections. Files and
 * related items are held until Save, which adds them to the new password;
 * Security is the form's own `security`.
 */
export function NewPasswordSidebar({
  organization,
  pending,
  onChange,
  security,
}: {
  organization: string;
  pending: Pending;
  onChange: (next: Pending) => void;
  security: ReactNode;
}) {
  const aside = useAside();
  if (aside.collapsed) {
    return (
      <PageAside label="Password sidebar">
        <RailEntries
          entries={[
            { ...SECTION_ICONS.attachments, count: pending.files.length },
            { ...SECTION_ICONS.related, count: pending.related.length },
            { ...SECTION_ICONS.revisions, count: 0 },
            SECTION_ICONS.security,
          ]}
          onOpen={aside.expand}
        />
      </PageAside>
    );
  }
  const key = (o: OrganizationItem) => `${o.item_type}:${o.item_id}`;
  return (
    <PageAside label="Password sidebar">
      <Stack gap="md" p="md" pt="lg">
        <Section
          title="Attachments"
          icon={<IconPaperclip aria-hidden size="1.25rem" stroke={1.5} />}
        >
          <Stack gap="sm">
            <Dropzone
              onFiles={(files) => {
                onChange({ ...pending, files: [...pending.files, ...files] });
              }}
            />
            {pending.files.length > 0 && (
              <Stack
                gap={4}
                component="ul"
                style={{ listStyle: "none", padding: 0, margin: 0 }}
              >
                {pending.files.map((f, i) => (
                  <li key={`${f.name}-${String(i)}`} className={classes.row}>
                    <IconPaperclip aria-hidden size="1rem" stroke={1.5} />
                    <div className={classes.rowMain}>
                      <Text size="sm" truncate>
                        {f.name}
                      </Text>
                    </div>
                    <Text size="xs" c="dimmed">
                      {formatBytes(f.size)}
                    </Text>
                    <ActionIcon
                      variant="subtle"
                      color="gray"
                      size="sm"
                      aria-label={`Remove ${f.name}`}
                      onClick={() => {
                        onChange({
                          ...pending,
                          files: pending.files.filter((_, j) => j !== i),
                        });
                      }}
                    >
                      <IconX aria-hidden size="0.875rem" />
                    </ActionIcon>
                  </li>
                ))}
              </Stack>
            )}
          </Stack>
        </Section>
        <Divider />
        <Section
          title="Related Items"
          icon={<IconTags aria-hidden size="1.25rem" stroke={1.5} />}
        >
          <Stack gap="xs">
            {pending.related.length === 0 ? (
              <Text size="xs" c="dimmed">
                No related items
              </Text>
            ) : (
              <Stack
                gap={4}
                component="ul"
                style={{ listStyle: "none", padding: 0, margin: 0 }}
              >
                {pending.related.map((r) => (
                  <li key={key(r)} className={classes.row}>
                    <Tooltip
                      label={ITEM_KINDS[r.item_type].singular}
                      openDelay={300}
                    >
                      <Box
                        component="span"
                        display="inline-flex"
                        aria-label={ITEM_KINDS[r.item_type].singular}
                      >
                        {ITEM_KINDS[r.item_type].icon}
                      </Box>
                    </Tooltip>
                    <div className={classes.rowMain}>
                      <Text size="sm" truncate>
                        {r.name}
                      </Text>
                    </div>
                    {r.detail !== "" && (
                      <Text size="xs" c="dimmed" truncate>
                        {r.detail}
                      </Text>
                    )}
                    <ActionIcon
                      variant="subtle"
                      color="gray"
                      size="sm"
                      aria-label={`Remove related item ${r.name}`}
                      onClick={() => {
                        onChange({
                          ...pending,
                          related: pending.related.filter(
                            (o) => key(o) !== key(r),
                          ),
                        });
                      }}
                    >
                      <IconX aria-hidden size="0.875rem" />
                    </ActionIcon>
                  </li>
                ))}
              </Stack>
            )}
            <AddRelated
              organization={organization}
              exclude={new Set(pending.related.map(key))}
              onPick={(item, done) => {
                onChange({ ...pending, related: [...pending.related, item] });
                done();
              }}
            />
          </Stack>
        </Section>
        <Divider />
        <Section
          title="Revisions"
          icon={<IconClock aria-hidden size="1.25rem" stroke={1.5} />}
        >
          <Text size="sm" c="dimmed">
            Versions are kept once the password is saved.
          </Text>
        </Section>
        <Divider />
        <Section
          title="Security"
          icon={
            <IconShieldHalfFilled aria-hidden size="1.25rem" stroke={1.5} />
          }
          defaultOpened={false}
        >
          {security}
        </Section>
      </Stack>
    </PageAside>
  );
}

/**
 * The collapsed sidebar: an icon per section, with how many it holds. Any of
 * them opens the sidebar again.
 */
function Rail({ password, onOpen }: { password: string; onOpen: () => void }) {
  const attachments = useQuery(attachmentsQueryOptions(password)).data?.length;
  const related = useQuery(relatedQueryOptions(password)).data?.length;
  const revisions = useQuery(revisionsQueryOptions(password)).data?.length;
  return (
    <RailEntries
      entries={[
        { ...SECTION_ICONS.attachments, count: attachments ?? 0 },
        { ...SECTION_ICONS.related, count: related ?? 0 },
        { ...SECTION_ICONS.revisions, count: revisions ?? 0 },
        SECTION_ICONS.security,
      ]}
      onOpen={onOpen}
    />
  );
}

/** The sidebar sections' titles and icons, for their rail entries. */
export const SECTION_ICONS = {
  attachments: {
    label: "Attachments",
    icon: <IconPaperclip aria-hidden size="1.25rem" stroke={1.5} />,
  },
  related: {
    label: "Related Items",
    icon: <IconTags aria-hidden size="1.25rem" stroke={1.5} />,
  },
  revisions: {
    label: "Revisions",
    icon: <IconClock aria-hidden size="1.25rem" stroke={1.5} />,
  },
  security: {
    label: "Security",
    icon: <IconShieldHalfFilled aria-hidden size="1.25rem" stroke={1.5} />,
  },
} satisfies Record<string, { label: string; icon: ReactNode }>;

export interface RailEntry {
  label: string;
  icon: ReactNode;
  count?: number;
}

/** The collapsed sidebar: an icon per section, which opens it again. */
export function RailEntries({
  entries,
  onOpen,
}: {
  entries: readonly RailEntry[];
  onOpen: () => void;
}) {
  return (
    <Stack gap={0} pt="xl" className={classes.rail}>
      {entries.map((e) => (
        <Tooltip key={e.label} label={e.label} position="left" openDelay={300}>
          <UnstyledButton
            className={classes.railEntry}
            aria-label={
              e.count === undefined ? e.label : `${e.label}: ${String(e.count)}`
            }
            onClick={onOpen}
          >
            {e.icon}
            {e.count !== undefined && (
              <Badge size="sm" variant="default" circle aria-hidden>
                {e.count}
              </Badge>
            )}
          </UnstyledButton>
        </Tooltip>
      ))}
    </Stack>
  );
}

/** A titled part of the sidebar that opens and closes. */
export function Section({
  title,
  icon,
  defaultOpened = true,
  children,
}: {
  title: string;
  icon: ReactNode;
  defaultOpened?: boolean;
  children: ReactNode;
}) {
  const [opened, setOpened] = useState(defaultOpened);
  const id = `sidebar-${title.toLowerCase().replace(/\W+/g, "-")}`;
  return (
    <section aria-labelledby={`${id}-title`}>
      <UnstyledButton
        className={classes.sectionToggle}
        aria-expanded={opened}
        aria-controls={id}
        onClick={() => {
          setOpened((o) => !o);
        }}
      >
        {icon}
        <Text
          id={`${id}-title`}
          component="h2"
          size="lg"
          fw={400}
          style={{ flex: 1 }}
        >
          {title}
        </Text>
        {opened ? (
          <IconChevronDown aria-hidden size="1rem" />
        ) : (
          <IconChevronRight aria-hidden size="1rem" />
        )}
      </UnstyledButton>
      <Collapse expanded={opened} id={id}>
        <Box pt="sm">{children}</Box>
      </Collapse>
    </section>
  );
}

export function Failed({ what, error }: { what: string; error: Error }) {
  return (
    <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
      {what} could not be loaded. {error.message}
    </Alert>
  );
}

/** An item's attachments, with a drop zone for more when it can be changed. */
export function Attachments({
  owner,
  writable,
}: {
  owner: ItemOwner;
  writable: boolean;
}) {
  const list = useQuery(attachmentsQueryOptions(owner));
  const upload = useUploadAttachments(owner);
  const remove = useDeleteAttachment(owner);
  const [deleting, setDeleting] = useState<Attachment | null>(null);

  return (
    <Stack gap="sm">
      {writable && (
        <Dropzone
          busy={upload.isPending}
          onFiles={(files) => {
            upload.mutate(files);
          }}
        />
      )}
      {upload.isError && (
        <Text size="sm" c="red">
          {upload.error.message}
        </Text>
      )}
      {remove.isError && (
        <Text size="sm" c="red">
          {remove.error.message}
        </Text>
      )}
      {list.error !== null && (
        <Failed what="The attachments" error={list.error} />
      )}
      {list.data?.length === 0 && !writable && (
        <Text size="sm" c="dimmed">
          No attachments
        </Text>
      )}
      {list.data !== undefined && list.data.length > 0 && (
        <Stack
          gap={4}
          component="ul"
          style={{ listStyle: "none", padding: 0, margin: 0 }}
        >
          {list.data.map((a) => (
            <li key={a.id} className={classes.row}>
              <IconDownload aria-hidden size="1rem" stroke={1.5} />
              <div className={classes.rowMain}>
                <Anchor
                  href={a.download_url}
                  download={a.name}
                  size="sm"
                  truncate
                  display="block"
                >
                  {a.name}
                </Anchor>
              </div>
              <Tooltip
                label={[a.created_by_name, DATE.format(new Date(a.created_at))]
                  .filter((part) => part !== null)
                  .join(", ")}
                openDelay={300}
              >
                <Text size="xs" c="dimmed">
                  {formatBytes(a.size)}
                </Text>
              </Tooltip>
              {writable && (
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  size="sm"
                  aria-label={`Delete ${a.name}`}
                  loading={remove.isPending && remove.variables === a.id}
                  onClick={() => {
                    setDeleting(a);
                  }}
                >
                  <IconX aria-hidden size="0.875rem" />
                </ActionIcon>
              )}
            </li>
          ))}
        </Stack>
      )}
      <Modal
        opened={deleting !== null}
        onClose={() => {
          setDeleting(null);
        }}
        title="Delete Attachment"
      >
        <Stack gap="md">
          <Text size="sm">
            Delete <strong>{deleting?.name}</strong>? This cannot be undone.
          </Text>
          <Group justify="flex-end" gap="sm">
            <Button
              variant="default"
              onClick={() => {
                setDeleting(null);
              }}
            >
              Cancel
            </Button>
            <Button
              color="red"
              onClick={() => {
                if (deleting !== null) remove.mutate(deleting.id);
                setDeleting(null);
              }}
            >
              Delete
            </Button>
          </Group>
        </Stack>
      </Modal>
    </Stack>
  );
}

/**
 * Where files are dropped or browsed for. Files over the size limit are
 * named and left out; the rest go to `onFiles`.
 */
function Dropzone({
  busy = false,
  onFiles,
}: {
  busy?: boolean;
  onFiles: (files: File[]) => void;
}) {
  const [active, setActive] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const send = (files: readonly File[]) => {
    const big = files.filter((f) => f.size > MAX_ATTACHMENT_BYTES);
    setRefused(
      big.length === 0
        ? null
        : `${big.map((f) => f.name).join(", ")} ${big.length === 1 ? "is" : "are"} larger than 512 MB.`,
    );
    const ok = files.filter((f) => f.size <= MAX_ATTACHMENT_BYTES);
    if (ok.length > 0) onFiles(ok);
  };
  const onDrop = (e: DragEvent) => {
    e.preventDefault();
    setActive(false);
    send(Array.from(e.dataTransfer.files));
  };

  return (
    <>
      <div
        className={classes.dropzone}
        data-active={active || undefined}
        onDragOver={(e) => {
          e.preventDefault();
          setActive(true);
        }}
        onDragLeave={() => {
          setActive(false);
        }}
        onDrop={onDrop}
      >
        {busy ? (
          <Group gap="xs">
            <Loader size="xs" aria-hidden />
            <Text size="sm">Uploading&hellip;</Text>
          </Group>
        ) : (
          <Text size="sm" fw={600}>
            <Anchor
              component="button"
              type="button"
              fw={600}
              onClick={() => input.current?.click()}
            >
              Browse
            </Anchor>{" "}
            or drop files to attach
          </Text>
        )}
        <Text size="sm" c="dimmed">
          Maximum file size of 512 MB each
        </Text>
        <input
          ref={input}
          type="file"
          multiple
          hidden
          aria-label="Files to attach"
          onChange={(e) => {
            send(Array.from(e.currentTarget.files ?? []));
            e.currentTarget.value = "";
          }}
        />
      </div>
      {refused !== null && (
        <Text size="sm" c="red">
          {refused}
        </Text>
      )}
    </>
  );
}

/** What each kind of item is called, and its icon. */
const ITEM_KINDS: Record<
  ItemKind,
  { singular: string; plural: string; icon: ReactNode }
> = {
  password: {
    singular: "Password",
    plural: "Passwords",
    icon: <IconKey aria-hidden size="1rem" stroke={1.5} />,
  },
  location: {
    singular: "Location",
    plural: "Locations",
    icon: <IconMapPin aria-hidden size="1rem" stroke={1.5} />,
  },
  document: {
    singular: "Document",
    plural: "Documents",
    icon: <IconFileText aria-hidden size="1rem" stroke={1.5} />,
  },
};

/** A related item's name: a link to its page, for items that have one. */
function RelatedName({
  organization,
  item: r,
}: {
  organization: string;
  item: RelatedItem;
}) {
  const name = `${r.name}${r.archived ? " (archived)" : ""}`;
  if (r.item_type === "password" && r.short_id !== null) {
    return (
      <Anchor
        size="sm"
        truncate
        display="block"
        c={r.archived ? "dimmed" : undefined}
        renderRoot={(props) => (
          <Link
            to="/organizations/$shortId/passwords/$passwordId"
            params={{ shortId: organization, passwordId: String(r.short_id) }}
            {...props}
          />
        )}
      >
        {name}
      </Anchor>
    );
  }
  if (r.item_type === "document" && r.short_id !== null) {
    return (
      <Anchor
        size="sm"
        truncate
        display="block"
        c={r.archived ? "dimmed" : undefined}
        renderRoot={(props) => (
          <Link
            to="/organizations/$shortId/documents/$documentId"
            params={{ shortId: organization, documentId: String(r.short_id) }}
            {...props}
          />
        )}
      >
        {name}
      </Anchor>
    );
  }
  return (
    <Text size="sm" truncate c={r.archived ? "dimmed" : undefined}>
      {name}
    </Text>
  );
}

/** An item's related items; `self` is its own "kind:id", never offered. */
export function RelatedItems({
  organization,
  owner,
  self,
  writable,
}: {
  organization: string;
  owner: ItemOwner;
  self: string;
  writable: boolean;
}) {
  const related = useQuery(relatedQueryOptions(owner));
  const add = useAddRelated(owner);
  const remove = useRemoveRelated();
  const linked = new Set(
    (related.data ?? []).map((r) => `${r.item_type}:${r.item_id}`),
  );
  linked.add(self);

  return (
    <Stack gap="xs">
      {related.error !== null && (
        <Failed what="The related items" error={related.error} />
      )}
      {related.data?.length === 0 && (
        <Text size="xs" c="dimmed">
          No related items
        </Text>
      )}
      {related.data !== undefined && related.data.length > 0 && (
        <Stack
          gap={4}
          component="ul"
          style={{ listStyle: "none", padding: 0, margin: 0 }}
        >
          {related.data.map((r) => (
            <li key={r.id} className={classes.row}>
              <Tooltip label={ITEM_KINDS[r.item_type].singular} openDelay={300}>
                <Box
                  component="span"
                  display="inline-flex"
                  aria-label={ITEM_KINDS[r.item_type].singular}
                >
                  {ITEM_KINDS[r.item_type].icon}
                </Box>
              </Tooltip>
              <div className={classes.rowMain}>
                <RelatedName organization={organization} item={r} />
              </div>
              {r.detail !== "" && (
                <Text size="xs" c="dimmed" truncate>
                  {r.detail}
                </Text>
              )}
              {writable && (
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  size="sm"
                  aria-label={`Remove related item ${r.name}`}
                  loading={remove.isPending && remove.variables === r.id}
                  onClick={() => {
                    remove.mutate(r.id);
                  }}
                >
                  <IconX aria-hidden size="0.875rem" />
                </ActionIcon>
              )}
            </li>
          ))}
        </Stack>
      )}
      {(add.isError || remove.isError) && (
        <Text size="sm" c="red">
          {(add.error ?? remove.error)?.message}
        </Text>
      )}
      {writable && (
        <AddRelated
          organization={organization}
          exclude={linked}
          busy={add.isPending}
          onPick={(item, done) => {
            add.mutate(
              { item_type: item.item_type, item_id: item.item_id },
              { onSuccess: done },
            );
          }}
        />
      )}
    </Stack>
  );
}

/**
 * Add Related Item, and the search it opens over the organization's items.
 * `exclude` holds "kind:id" keys not to offer; `onPick` calls `done` to close
 * the search once the item is added.
 */
function AddRelated({
  organization,
  exclude,
  busy = false,
  onPick,
}: {
  organization: string;
  exclude: ReadonlySet<string>;
  busy?: boolean;
  onPick: (item: OrganizationItem, done: () => void) => void;
}) {
  const [adding, setAdding] = useState(false);
  const all = useQuery({
    ...organizationItemsQueryOptions(organization),
    enabled: adding,
  });
  const byKey = new Map<string, OrganizationItem>();
  // Every kind of item, a group each, in the order the server lists them.
  const groups = new Map<ItemKind, { value: string; label: string }[]>();
  for (const o of all.data ?? []) {
    const key = `${o.item_type}:${o.item_id}`;
    if (o.archived || exclude.has(key)) continue;
    byKey.set(key, o);
    const list = groups.get(o.item_type) ?? [];
    list.push({
      value: key,
      label: o.detail === "" ? o.name : `${o.name} (${o.detail})`,
    });
    groups.set(o.item_type, list);
  }
  const choices = [...groups].map(([kind, items]) => ({
    group: ITEM_KINDS[kind].plural,
    items,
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
          Add Related Item
        </Button>
      </Box>
    );
  }
  return (
    <Group gap="xs" wrap="nowrap" align="flex-end">
      <Select
        style={{ flex: 1 }}
        label="Item"
        placeholder={all.isPending ? "Loading…" : "Search this organization"}
        data={choices}
        searchable
        autoFocus
        nothingFoundMessage="Nothing else in this organization"
        value={null}
        onChange={(value) => {
          const item = value === null ? undefined : byKey.get(value);
          if (item !== undefined) {
            onPick(item, () => {
              setAdding(false);
            });
          }
        }}
        disabled={busy}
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
  );
}

function Revisions({
  organization,
  password: p,
  version,
}: {
  organization: string;
  password: PasswordDetail;
  version: number | undefined;
}) {
  const revisions = useQuery(revisionsQueryOptions(p.id));
  if (revisions.error !== null)
    return <Failed what="The revisions" error={revisions.error} />;
  if (revisions.data === undefined)
    return <Loader size="xs" aria-label="Loading revisions" />;
  return (
    <Stack
      gap={4}
      component="ol"
      style={{ listStyle: "none", padding: 0, margin: 0 }}
    >
      {revisions.data.map((r) => {
        const shown = version === undefined ? r.live : r.version_id === version;
        return (
          <li key={r.id} className={classes.row}>
            <IconKey aria-hidden size="1rem" stroke={1.5} />
            <div className={classes.rowMain}>
              <Anchor
                size="sm"
                className={shown ? classes.current : undefined}
                aria-current={shown ? "page" : undefined}
                renderRoot={(props) => (
                  <Link
                    to="/organizations/$shortId/passwords/$passwordId"
                    params={{
                      shortId: organization,
                      passwordId: String(p.short_id),
                    }}
                    search={r.live ? {} : { version_id: r.version_id }}
                    {...props}
                  />
                )}
              >
                {DATE.format(new Date(r.created_at))}
              </Anchor>
              {r.live && (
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
  password: p,
  writable,
}: {
  organization: string;
  organizationName: string;
  password: PasswordDetail;
  writable: boolean;
}) {
  const update = useUpdatePassword();
  return (
    <AccessControl
      noun="password"
      organization={organization}
      organizationName={organizationName}
      current={{
        access: p.access,
        userIds: p.access_user_ids,
        groupIds: p.access_group_ids,
        createdBy: p.created_by,
      }}
      writable={writable}
      pending={update.isPending}
      error={update.error}
      onSave={(body) => {
        update.mutate({ id: p.id, body });
      }}
    />
  );
}

/** Who can access an item now. */
export interface CurrentAccess {
  access: AccessLevel;
  userIds: readonly string[];
  groupIds: readonly string[];
  createdBy: string | null;
}

/**
 * Who can access an item: everyone in the organization, specific groups and
 * users, or only its creator. Everyone and Only me save at once; the lists
 * wait for Save Access.
 */
export function AccessControl({
  noun,
  organization,
  organizationName,
  current: p,
  writable,
  pending,
  error,
  onSave,
}: {
  noun: string;
  organization: string;
  organizationName: string;
  current: CurrentAccess;
  writable: boolean;
  pending: boolean;
  error: Error | null;
  onSave: (body: {
    access: AccessLevel;
    access_user_ids: string[];
    access_group_ids: string[];
  }) => void;
}) {
  const me = useCurrentUser();
  const mine = p.createdBy === me.id;
  const [level, setLevel] = useState<AccessLevel>(p.access);
  const [users, setUsers] = useState<string[]>([...p.userIds]);
  const [groups, setGroups] = useState<string[]>([...p.groupIds]);
  const options = useQuery({
    ...accessOptionsQueryOptions(organization),
    enabled: level === "specific",
  });
  const same = (a: readonly string[], b: readonly string[]) =>
    a.length === b.length && [...a].sort().join() === [...b].sort().join();
  const dirty =
    level === "specific" &&
    (p.access !== "specific" ||
      !same(users, p.userIds) ||
      !same(groups, p.groupIds));

  const save = (access: AccessLevel) => {
    onSave({
      access,
      access_user_ids: access === "specific" ? users : [],
      access_group_ids: access === "specific" ? groups : [],
    });
  };

  return (
    <Stack gap="md">
      <Radio.Group
        aria-label={`Who can access this ${noun}`}
        value={level}
        onChange={(value) => {
          const next = value;
          setLevel(next);
          // Everyone and Only me take effect at once; specific waits for its lists.
          if (next !== "specific" && next !== p.access) save(next);
        }}
      >
        <Stack gap="sm">
          <Radio
            value="organization"
            disabled={!writable}
            label={
              <>
                All Papyrus users with access to{" "}
                <strong>{organizationName}</strong> can access this {noun}
              </>
            }
          />
          <Radio
            value="specific"
            disabled={!writable}
            label={`Specific groups and/or users can access this ${noun}`}
          />
          <Radio
            value="private"
            disabled={!writable}
            label={
              <Group gap={6} wrap="nowrap">
                <span>{mine ? "Only me" : "Only the user who created it"}</span>
                <Tooltip
                  label={`Administrators can see every ${noun} in the organizations they access.`}
                  multiline
                  w="16rem"
                >
                  <Box
                    component="span"
                    c="dimmed"
                    display="inline-flex"
                    aria-label="About Only me"
                  >
                    <IconInfoCircle aria-hidden size="1rem" />
                  </Box>
                </Tooltip>
              </Group>
            }
          />
        </Stack>
      </Radio.Group>
      {level === "specific" && (
        <Stack gap="sm">
          {options.error !== null && (
            <Failed what="The users and groups" error={options.error} />
          )}
          <MultiSelect
            label="Groups"
            placeholder="Search groups"
            data={(options.data?.groups ?? []).map((g) => ({
              value: g.id,
              label: g.name,
            }))}
            searchable
            clearable
            disabled={!writable}
            nothingFoundMessage="No such group"
            value={groups}
            onChange={setGroups}
          />
          <MultiSelect
            label="Users"
            placeholder="Search users"
            data={(options.data?.users ?? []).map((u) => ({
              value: u.id,
              label:
                u.name === ""
                  ? (u.email ?? u.id)
                  : `${u.name} (${u.email ?? ""})`,
            }))}
            searchable
            clearable
            disabled={!writable}
            nothingFoundMessage="No such user"
            value={users}
            onChange={setUsers}
          />
          <Text size="xs" c="dimmed">
            You{mine ? "" : ", its creator"} and administrators can always see
            it.
          </Text>
          {writable && dirty && (
            <Group gap="sm">
              <Button
                variant="default"
                onClick={() => {
                  setLevel(p.access);
                  setUsers([...p.userIds]);
                  setGroups([...p.groupIds]);
                }}
              >
                Cancel
              </Button>
              <Button
                loading={pending}
                onClick={() => {
                  save("specific");
                }}
              >
                Save Access
              </Button>
            </Group>
          )}
        </Stack>
      )}
      {error !== null && (
        <Text size="sm" c="red">
          {error.message}
        </Text>
      )}
    </Stack>
  );
}
