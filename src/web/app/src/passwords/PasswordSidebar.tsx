// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Anchor,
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
import {
  MAX_ATTACHMENT_BYTES,
  accessOptionsQueryOptions,
  attachmentsQueryOptions,
  passwordListQueryOptions,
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
  type PasswordDetail,
} from "./queries";
import classes from "./PasswordSidebar.module.css";

const DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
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
export function PasswordSidebar({ organization, organizationName, password: p, version }: Props) {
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

  return (
    <Box component="aside" aria-label="Password sidebar" className={classes.sidebar}>
      <Stack gap="md">
        <Group gap="xs">
          {canEdit && !archived && (
            <Button
              variant={editing ? "filled" : "default"}
              leftSection={<IconPencil aria-hidden size="1rem" />}
              aria-current={editing ? "page" : undefined}
              renderRoot={(props) => (
                <Link to="/organizations/$shortId/passwords/$passwordId/edit" params={params} {...props} />
              )}
            >
              Edit
            </Button>
          )}
          {canArchive && (
            <Button
              variant="default"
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
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {archive.error.message}
          </Alert>
        )}
        <Divider />
        <Section title="Attachments" icon={<IconPaperclip aria-hidden size="1.25rem" stroke={1.5} />}>
          <Attachments password={p.id} writable={writable} />
        </Section>
        <Divider />
        <Section title="Related Items" icon={<IconTags aria-hidden size="1.25rem" stroke={1.5} />}>
          <RelatedItems organization={organization} password={p} writable={writable} />
        </Section>
        <Divider />
        <Section title="Revisions" icon={<IconClock aria-hidden size="1.25rem" stroke={1.5} />}>
          <Revisions organization={organization} password={p} version={version} />
        </Section>
        <Divider />
        <Section
          title="Security"
          icon={<IconShieldHalfFilled aria-hidden size="1.25rem" stroke={1.5} />}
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
    </Box>
  );
}

/** A titled part of the sidebar that opens and closes. */
function Section({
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
        <Text id={`${id}-title`} component="h2" size="lg" fw={400} style={{ flex: 1 }}>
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

function Failed({ what, error }: { what: string; error: Error }) {
  return (
    <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
      {what} could not be loaded. {error.message}
    </Alert>
  );
}

function Attachments({ password, writable }: { password: string; writable: boolean }) {
  const list = useQuery(attachmentsQueryOptions(password));
  const upload = useUploadAttachments(password);
  const remove = useDeleteAttachment(password);
  const [active, setActive] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<Attachment | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const send = (files: readonly File[]) => {
    const big = files.filter((f) => f.size > MAX_ATTACHMENT_BYTES);
    setRefused(
      big.length === 0
        ? null
        : `${big.map((f) => f.name).join(", ")} ${big.length === 1 ? "is" : "are"} larger than 512 MB.`,
    );
    const ok = files.filter((f) => f.size <= MAX_ATTACHMENT_BYTES);
    if (ok.length > 0) upload.mutate(ok);
  };
  const onDrop = (e: DragEvent) => {
    e.preventDefault();
    setActive(false);
    send(Array.from(e.dataTransfer.files));
  };

  return (
    <Stack gap="sm">
      {writable && (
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
          {upload.isPending ? (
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
      )}
      {refused !== null && (
        <Text size="sm" c="red">
          {refused}
        </Text>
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
      {list.error !== null && <Failed what="The attachments" error={list.error} />}
      {list.data?.length === 0 && !writable && (
        <Text size="sm" c="dimmed">
          No attachments
        </Text>
      )}
      {list.data !== undefined && list.data.length > 0 && (
        <Stack gap={4} component="ul" style={{ listStyle: "none", padding: 0, margin: 0 }}>
          {list.data.map((a) => (
            <li key={a.id} className={classes.row}>
              <IconDownload aria-hidden size="1rem" stroke={1.5} />
              <div className={classes.rowMain}>
                <Anchor href={a.download_url} download={a.name} size="sm" truncate display="block">
                  {a.name}
                </Anchor>
              </div>
              <Tooltip
                label={`${a.created_by_name ?? "Unknown"}, ${DATE.format(new Date(a.created_at))}`}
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

function RelatedItems({
  organization,
  password: p,
  writable,
}: {
  organization: string;
  password: PasswordDetail;
  writable: boolean;
}) {
  const related = useQuery(relatedQueryOptions(p.id));
  const [adding, setAdding] = useState(false);
  const all = useQuery({ ...passwordListQueryOptions(organization), enabled: adding });
  const add = useAddRelated(p.id);
  const remove = useRemoveRelated();
  const linked = new Set((related.data ?? []).map((r) => r.item_id));
  const choices = (all.data?.passwords ?? [])
    .filter((o) => o.id !== p.id && !linked.has(o.id) && o.archived_at === null)
    .map((o) => ({ value: o.id, label: o.category === "" ? o.name : `${o.name} (${o.category})` }));

  return (
    <Stack gap="xs">
      {related.error !== null && <Failed what="The related items" error={related.error} />}
      {related.data?.length === 0 && (
        <Text size="xs" c="dimmed">
          No related items
        </Text>
      )}
      {related.data !== undefined && related.data.length > 0 && (
        <Stack gap={4} component="ul" style={{ listStyle: "none", padding: 0, margin: 0 }}>
          {related.data.map((r) => (
            <li key={r.id} className={classes.row}>
              <IconKey aria-hidden size="1rem" stroke={1.5} />
              <div className={classes.rowMain}>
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
                  {r.name}
                  {r.archived ? " (archived)" : ""}
                </Anchor>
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
      {writable &&
        (adding ? (
          <Group gap="xs" wrap="nowrap" align="flex-end">
            <Select
              style={{ flex: 1 }}
              label="Password"
              placeholder={all.isPending ? "Loading…" : "Search this organization's passwords"}
              data={choices}
              searchable
              autoFocus
              nothingFoundMessage="No other passwords"
              value={null}
              onChange={(value) => {
                if (value !== null) {
                  add.mutate(value, {
                    onSuccess: () => {
                      setAdding(false);
                    },
                  });
                }
              }}
              disabled={add.isPending}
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
        ) : (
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
        ))}
    </Stack>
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
  if (revisions.error !== null) return <Failed what="The revisions" error={revisions.error} />;
  if (revisions.data === undefined) return <Loader size="xs" aria-label="Loading revisions" />;
  return (
    <Stack gap={4} component="ol" style={{ listStyle: "none", padding: 0, margin: 0 }}>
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
                    params={{ shortId: organization, passwordId: String(p.short_id) }}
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
            <Text size="xs" c="dimmed" truncate>
              {r.created_by_name ?? "Unknown"}
            </Text>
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
  const me = useCurrentUser();
  const mine = p.created_by === me.id;
  const update = useUpdatePassword();
  const [level, setLevel] = useState<AccessLevel>(p.access);
  const [users, setUsers] = useState<string[]>(p.access_user_ids);
  const [groups, setGroups] = useState<string[]>(p.access_group_ids);
  const options = useQuery({
    ...accessOptionsQueryOptions(organization),
    enabled: level === "specific",
  });
  const same = (a: readonly string[], b: readonly string[]) =>
    a.length === b.length && [...a].sort().join() === [...b].sort().join();
  const dirty =
    level === "specific" &&
    (p.access !== "specific" ||
      !same(users, p.access_user_ids) ||
      !same(groups, p.access_group_ids));

  const save = (access: AccessLevel) => {
    update.mutate({
      id: p.id,
      body: {
        access,
        access_user_ids: access === "specific" ? users : [],
        access_group_ids: access === "specific" ? groups : [],
      },
    });
  };

  return (
    <Stack gap="md">
      <Radio.Group
        aria-label="Who can access this password"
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
                All Papyrus users with access to <strong>{organizationName}</strong> can access this
                password
              </>
            }
          />
          <Radio
            value="specific"
            disabled={!writable}
            label="Specific groups and/or users can access this password"
          />
          <Radio
            value="private"
            disabled={!writable}
            label={
              <Group gap={6} wrap="nowrap">
                <span>{mine ? "Only me" : "Only the user who created it"}</span>
                <Tooltip
                  label="Administrators can see every password in the organizations they access."
                  multiline
                  w="16rem"
                >
                  <Box component="span" c="dimmed" display="inline-flex" aria-label="About Only me">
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
          {options.error !== null && <Failed what="The users and groups" error={options.error} />}
          <MultiSelect
            label="Groups"
            placeholder="Search groups"
            data={(options.data?.groups ?? []).map((g) => ({ value: g.id, label: g.name }))}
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
              label: u.name === "" ? (u.email ?? u.id) : `${u.name} (${u.email ?? ""})`,
            }))}
            searchable
            clearable
            disabled={!writable}
            nothingFoundMessage="No such user"
            value={users}
            onChange={setUsers}
          />
          <Text size="xs" c="dimmed">
            You{mine ? "" : ", its creator"} and administrators can always see it.
          </Text>
          {writable && dirty && (
            <Group gap="sm">
              <Button
                variant="default"
                onClick={() => {
                  setLevel(p.access);
                  setUsers(p.access_user_ids);
                  setGroups(p.access_group_ids);
                }}
              >
                Cancel
              </Button>
              <Button
                loading={update.isPending}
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
      {update.isError && (
        <Text size="sm" c="red">
          {update.error.message}
        </Text>
      )}
    </Stack>
  );
}
