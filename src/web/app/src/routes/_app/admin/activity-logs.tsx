// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Anchor,
  Center,
  Code,
  Group,
  Loader,
  Pagination,
  Popover,
  Select,
  Stack,
  Text,
  Title,
  Tooltip,
} from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle, IconInfoCircle } from "@tabler/icons-react";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { actionWords, categoryLabel } from "../../../activity/words";
import {
  activityLogCategoriesQueryOptions,
  activityLogQueryOptions,
  type LogEntry,
} from "../../../activity/queries";
import { organizationsQueryOptions } from "../../../admin/organizationsQuery";
import { usersQueryOptions } from "../../../admin/users";
import { RequirePermission, useCan } from "../../../auth/guards";
import { DataTable, type Column } from "../../../components/DataTable";
import { UserAvatar } from "../../../components/UserAvatar";
import { usePageTitle } from "../../../components/usePageTitle";
import { relativeTime } from "../../../passwords/PasswordPage";

const PER_PAGE = 50;
const DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "medium" });

interface LogSearch {
  user?: string;
  organization?: string;
  kind?: string;
  page?: number;
}

const text = (v: unknown) => (typeof v === "string" && v !== "" ? v : undefined);

export const Route = createFileRoute("/_app/admin/activity-logs")({
  staticData: { crumb: "Activity Logs" },
  validateSearch: (search: Record<string, unknown>): LogSearch => {
    const page = Number(search.page);
    return {
      user: text(search.user),
      organization: text(search.organization),
      kind: text(search.kind),
      page: Number.isInteger(page) && page > 1 ? page : undefined,
    };
  },
  component: () => (
    <RequirePermission permission="activity_logs.view">
      <ActivityLogsPage />
    </RequirePermission>
  ),
});

/** Everything everyone did, newest first, a page at a time, by filter. */
function ActivityLogsPage() {
  usePageTitle("Activity Logs");
  const search = Route.useSearch();
  const navigate = useNavigate({ from: Route.fullPath });
  const canSeeUsers = useCan("users.manage");
  const page = search.page ?? 1;
  const log = useQuery(
    activityLogQueryOptions({
      user_id: search.user,
      organization_id: search.organization,
      category: search.kind,
      page,
      per_page: PER_PAGE,
    }),
  );
  const users = useQuery({ ...usersQueryOptions, enabled: canSeeUsers });
  const organizations = useQuery(organizationsQueryOptions);
  const categories = useQuery(activityLogCategoriesQueryOptions);

  /** Changes a filter, back to the first page. */
  const filter = (change: Partial<LogSearch>) => {
    void navigate({ search: (prev) => ({ ...prev, ...change, page: undefined }) });
  };
  const pages = Math.max(1, Math.ceil((log.data?.total ?? 0) / PER_PAGE));

  const columns: Column<LogEntry>[] = [
    {
      key: "at",
      header: "When",
      width: "11rem",
      render: (e) => (
        <Tooltip label={DATE.format(new Date(e.at))} openDelay={300}>
          <Text size="sm" w="fit-content">
            {relativeTime(e.at)}
          </Text>
        </Tooltip>
      ),
    },
    {
      key: "user",
      header: "User",
      width: "14rem",
      render: (e) =>
        e.actor_name === null ? (
          <Text size="sm" c="dimmed">
            {typeof e.detail.email === "string" ? e.detail.email : "—"}
          </Text>
        ) : (
          <Group gap="xs" wrap="nowrap">
            <UserAvatar user={{ avatar_url: e.actor_avatar_url }} size="sm" />
            <Anchor
              component="button"
              type="button"
              size="sm"
              truncate
              title={`Only ${e.actor_name}`}
              onClick={() => {
                filter({ user: e.actor_id ?? undefined });
              }}
            >
              {e.actor_name}
            </Anchor>
          </Group>
        ),
    },
    {
      key: "action",
      header: "Action",
      render: (e) => {
        const w = actionWords(e.action);
        return (
          <Text size="sm">
            {w.verb}
            {w.noun !== undefined && ` ${w.noun}`}
          </Text>
        );
      },
    },
    {
      key: "item",
      header: "Item",
      render: (e) => <ItemCell entry={e} canSeeUsers={canSeeUsers} />,
    },
    {
      key: "organization",
      header: "Organization",
      width: "12rem",
      render: (e) =>
        e.organization === null ? (
          <Text size="sm" c="dimmed">
            —
          </Text>
        ) : (
          <Anchor
            size="sm"
            truncate
            renderRoot={(props) => (
              <Link
                to="/organizations/$shortId"
                params={{ shortId: String(e.organization?.short_id) }}
                {...props}
              />
            )}
          >
            {e.organization.name}
          </Anchor>
        ),
    },
    {
      key: "ip",
      header: "IP Address",
      width: "9rem",
      render: (e) => (
        <Text size="sm" c={e.ip === null ? "dimmed" : undefined} ff="monospace">
          {e.ip ?? "—"}
        </Text>
      ),
    },
    {
      key: "detail",
      header: "Details",
      headerLabel: <span />,
      width: "3rem",
      render: (e) => <Details entry={e} />,
    },
  ];

  return (
    <Stack gap="md">
      <Title order={1}>Activity Logs</Title>
      <Group gap="sm" align="flex-end">
        {canSeeUsers && (
          <Select
            label="User"
            placeholder="Everyone"
            w="16rem"
            searchable
            clearable
            data={(users.data ?? []).map((u) => ({
              value: u.id,
              label: [u.first_name, u.last_name].filter(Boolean).join(" ") || u.email,
            }))}
            value={search.user ?? null}
            onChange={(v) => {
              filter({ user: v ?? undefined });
            }}
          />
        )}
        <Select
          label="Organization"
          placeholder="All"
          w="16rem"
          searchable
          clearable
          data={(organizations.data ?? []).map((o) => ({ value: o.id, label: o.name }))}
          value={search.organization ?? null}
          onChange={(v) => {
            filter({ organization: v ?? undefined });
          }}
        />
        <Select
          label="Kind"
          placeholder="Everything"
          w="14rem"
          clearable
          data={(categories.data ?? []).map((c) => ({ value: c, label: categoryLabel(c) }))}
          value={search.kind ?? null}
          onChange={(v) => {
            filter({ kind: v ?? undefined });
          }}
        />
        {!canSeeUsers && search.user !== undefined && (
          <Anchor
            component="button"
            type="button"
            size="sm"
            pb={8}
            onClick={() => {
              filter({ user: undefined });
            }}
          >
            Everyone
          </Anchor>
        )}
      </Group>
      {log.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
          The activity log could not be loaded. {log.error.message}
        </Alert>
      )}
      {log.isPending && (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading activity" />
        </Center>
      )}
      {log.data !== undefined && (
        <>
          <Text size="sm" c="dimmed">
            {log.data.total} {log.data.total === 1 ? "entry" : "entries"}
          </Text>
          {log.data.items.length > 0 && (
            <DataTable
              id="activity-log"
              label="Activity log"
              columns={columns}
              rows={log.data.items}
              rowKey={(e) => e.id}
              sort={null}
              onSortChange={() => undefined}
              minWidth="60rem"
            />
          )}
          {pages > 1 && (
            <Pagination
              total={pages}
              value={page}
              onChange={(p) => {
                void navigate({ search: (prev) => ({ ...prev, page: p === 1 ? undefined : p }) });
              }}
            />
          )}
        </>
      )}
    </Stack>
  );
}

/** What was acted on: a link to its page where it has one. */
function ItemCell({ entry: e, canSeeUsers }: { entry: LogEntry; canSeeUsers: boolean }) {
  if (e.resource_name === null) {
    return (
      <Text size="sm" c="dimmed">
        —
      </Text>
    );
  }
  const org = e.organization === null ? undefined : String(e.organization.short_id);
  const id = e.resource_short_id === null ? undefined : String(e.resource_short_id);
  let link: ReactNode = null;
  const anchor = (root: (props: Record<string, unknown>) => ReactNode) => (
    <Anchor size="sm" truncate renderRoot={root}>
      {e.resource_name}
    </Anchor>
  );
  if (id !== undefined) {
    if (e.resource_type === "password" && org !== undefined) {
      link = anchor((props) => (
        <Link to="/organizations/$shortId/passwords/$passwordId" params={{ shortId: org, passwordId: id }} {...props} />
      ));
    } else if (e.resource_type === "document" && org !== undefined) {
      link = anchor((props) => (
        <Link to="/organizations/$shortId/documents/$documentId" params={{ shortId: org, documentId: id }} {...props} />
      ));
    } else if (e.resource_type === "organization") {
      link = anchor((props) => <Link to="/organizations/$shortId" params={{ shortId: id }} {...props} />);
    } else if (e.resource_type === "user" && canSeeUsers) {
      link = anchor((props) => <Link to="/admin/users/$shortId/edit" params={{ shortId: id }} {...props} />);
    }
  }
  return (
    link ?? (
      <Text size="sm" truncate>
        {e.resource_name}
      </Text>
    )
  );
}

/** What else was recorded about an entry, if anything. */
function Details({ entry: e }: { entry: LogEntry }) {
  if (Object.keys(e.detail).length === 0) return null;
  return (
    <Popover position="left" withArrow shadow="md">
      <Popover.Target>
        <ActionIcon variant="subtle" color="gray" aria-label="Details">
          <IconInfoCircle aria-hidden size="1rem" />
        </ActionIcon>
      </Popover.Target>
      <Popover.Dropdown maw="32rem">
        <Code block>{JSON.stringify(e.detail, null, 2)}</Code>
      </Popover.Dropdown>
    </Popover>
  );
}
