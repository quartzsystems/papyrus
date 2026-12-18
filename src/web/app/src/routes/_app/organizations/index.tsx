// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Center,
  Group,
  Loader,
  Pagination,
  Paper,
  Stack,
  Text,
  TextInput,
  Title,
} from "@mantine/core";
import { useDebouncedValue } from "@mantine/hooks";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle, IconArchive, IconPlus, IconSearch } from "@tabler/icons-react";
import { createFileRoute, Link } from "@tanstack/react-router";
import { useState } from "react";
import { useAllOrganizations, useCan } from "../../../auth/guards";
import type { SortState } from "../../../components/DataTable";
import { usePageTitle } from "../../../components/usePageTitle";
import { ArchiveOrganizationsModal } from "../../../organizations/ArchiveOrganizationsModal";
import { OrganizationsTable } from "../../../organizations/OrganizationsTable";
import {
  organizationPageQueryOptions,
  shortcutsQueryOptions,
  type OrganizationView,
  type SortKey,
} from "../../../organizations/queries";
import { FavoritesIcon, RecentsIcon, ShortcutSection } from "../../../organizations/Shortcuts";

export const Route = createFileRoute("/_app/organizations/")({
  component: OrganizationsPage,
});

const PAGE_SIZE = 50;
const COUNT = new Intl.NumberFormat();

function OrganizationsPage() {
  usePageTitle("Organizations");
  const mayCreate = useCan("organizations.create");
  const hasAll = useAllOrganizations();
  const canCreate = mayCreate && hasAll;
  const canArchive = useCan("organizations.archive");
  const [search, setSearch] = useState("");
  const [q] = useDebouncedValue(search.trim(), 250);
  const [sort, setSort] = useState<SortState>({ key: "name", direction: "asc" });
  const [page, setPage] = useState(1);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [archiving, setArchiving] = useState<OrganizationView[] | null>(null);

  const list = useQuery(
    organizationPageQueryOptions({
      q,
      sort: sort.key as SortKey,
      order: sort.direction,
      offset: (page - 1) * PAGE_SIZE,
      limit: PAGE_SIZE,
    }),
  );
  const shortcuts = useQuery(shortcutsQueryOptions);
  const items = list.data?.items ?? [];
  const pages = Math.max(1, Math.ceil((list.data?.matching ?? 0) / PAGE_SIZE));
  const chosen = items.filter((o) => selected.has(o.id));

  /** A new search, sort or page starts with nothing selected. */
  const reset = () => {
    setSelected(new Set());
  };

  return (
    <Stack gap="lg">
      <Group justify="space-between" wrap="nowrap">
        <Title order={1}>Organizations</Title>
        {canCreate && (
          <Button component={Link} to="/organizations/new" leftSection={<IconPlus aria-hidden size="1rem" />}>
            New
          </Button>
        )}
      </Group>

      {shortcuts.data !== undefined && (
        <>
          <ShortcutSection
            title="Recents"
            icon={<RecentsIcon />}
            organizations={shortcuts.data.recents}
            empty="Organizations you open or create appear here."
          />
          <ShortcutSection
            title="Favorites"
            icon={<FavoritesIcon />}
            organizations={shortcuts.data.favorites}
            empty="Star an organization in the list below to keep it here."
          />
        </>
      )}

      <Stack gap="sm">
        <Group gap="md" wrap="nowrap">
          <TextInput
            aria-label="Search organizations"
            placeholder="Search by name, type or status"
            leftSection={<IconSearch aria-hidden size="1rem" stroke={1.75} />}
            value={search}
            onChange={(e) => {
              setSearch(e.currentTarget.value);
              setPage(1);
              reset();
            }}
            style={{ flex: 1 }}
          />
          {list.data !== undefined && (
            <Text size="sm" fw={600} style={{ whiteSpace: "nowrap" }} aria-live="polite">
              {COUNT.format(list.data.matching)} of {COUNT.format(list.data.total)}
            </Text>
          )}
        </Group>

        {chosen.length > 0 && (
          <Paper withBorder px="md" py="xs">
            <Group justify="space-between">
              <Text size="sm">{chosen.length === 1 ? "1 selected" : `${String(chosen.length)} selected`}</Text>
              <Group gap="xs">
                <Button variant="default" size="xs" onClick={reset}>
                  Clear Selection
                </Button>
                {canArchive && (
                  <Button
                    color="red.8"
                    size="xs"
                    leftSection={<IconArchive aria-hidden size="0.875rem" />}
                    onClick={() => {
                      setArchiving(chosen);
                    }}
                  >
                    Archive
                  </Button>
                )}
              </Group>
            </Group>
          </Paper>
        )}

        {list.isPending && (
          <Center py="xl">
            <Loader size="sm" aria-label="Loading organizations" />
          </Center>
        )}
        {list.error !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The organizations could not be loaded. {list.error.message}
          </Alert>
        )}
        {list.data !== undefined && list.data.total === 0 && (
          <Text size="sm" c="dimmed">
            No organizations yet.{canCreate ? " Choose New to add the first one." : ""}
          </Text>
        )}
        {list.data !== undefined && list.data.total > 0 && list.data.matching === 0 && (
          <Text size="sm" c="dimmed">
            No organizations match &ldquo;{q}&rdquo;.
          </Text>
        )}
        {items.length > 0 && (
          <OrganizationsTable
            organizations={items}
            sort={sort}
            onSortChange={(next) => {
              setSort(next);
              setPage(1);
              reset();
            }}
            selected={selected}
            onSelectedChange={setSelected}
            onArchive={setArchiving}
          />
        )}
        {pages > 1 && (
          <Group justify="center">
            <Pagination
              total={pages}
              value={page}
              onChange={(p) => {
                setPage(p);
                reset();
              }}
            />
          </Group>
        )}
      </Stack>

      <ArchiveOrganizationsModal
        organizations={archiving}
        onClose={() => {
          setArchiving(null);
        }}
        onArchived={() => {
          setArchiving(null);
          reset();
        }}
      />
    </Stack>
  );
}
