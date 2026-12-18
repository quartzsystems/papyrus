// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Anchor, Checkbox, Group, Text, Tooltip } from "@mantine/core";
import { IconArchive, IconPencil, IconStar, IconStarFilled } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCan } from "../auth/guards";
import { DataTable, type Column, type SortState } from "../components/DataTable";
import { useSetFavorite, type OrganizationView } from "./queries";

function None() {
  return (
    <Text span size="sm" c="dimmed">
      —
    </Text>
  );
}

interface Props {
  organizations: readonly OrganizationView[];
  sort: SortState;
  onSortChange: (sort: SortState) => void;
  selected: ReadonlySet<string>;
  onSelectedChange: (selected: Set<string>) => void;
  onArchive: (organizations: OrganizationView[]) => void;
}

/** A page of organizations: select, favorite, edit and archive. */
export function OrganizationsTable({
  organizations,
  sort,
  onSortChange,
  selected,
  onSelectedChange,
  onArchive,
}: Props) {
  const canEdit = useCan("organizations.edit");
  const canArchive = useCan("organizations.archive");
  const favorite = useSetFavorite();

  const all = organizations.length > 0 && organizations.every((o) => selected.has(o.id));
  const some = organizations.some((o) => selected.has(o.id));
  const toggle = (id: string) => {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    onSelectedChange(next);
  };

  const columns: Column<OrganizationView>[] = [
    {
      key: "select",
      header: "Select",
      width: "3rem",
      resizable: false,
      headerContent: (
        <Checkbox
          aria-label="Select all on this page"
          checked={all}
          indeterminate={some && !all}
          onChange={() => {
            onSelectedChange(all ? new Set() : new Set(organizations.map((o) => o.id)));
          }}
        />
      ),
      render: (org) => (
        <Checkbox
          aria-label={`Select ${org.name}`}
          checked={selected.has(org.id)}
          onChange={() => {
            toggle(org.id);
          }}
        />
      ),
    },
    {
      key: "favorite",
      header: "Favorite",
      headerLabel: <IconStar aria-hidden size="1rem" stroke={1.75} />,
      width: "4rem",
      resizable: false,
      sortable: true,
      render: (org) => {
        const on = org.favorite;
        const Star = on ? IconStarFilled : IconStar;
        return (
          <Tooltip label={on ? "Remove from favorites" : "Add to favorites"} openDelay={400}>
            <ActionIcon
              variant="subtle"
              color={on ? undefined : "gray"}
              aria-label={on ? `Remove ${org.name} from favorites` : `Add ${org.name} to favorites`}
              aria-pressed={on}
              onClick={() => {
                favorite.mutate({ id: org.id, favorite: !on });
              }}
            >
              <Star
                aria-hidden
                size="1rem"
                stroke={1.75}
                color={on ? "var(--mantine-primary-color-filled)" : undefined}
              />
            </ActionIcon>
          </Tooltip>
        );
      },
    },
    {
      key: "name",
      header: "Name",
      sortable: true,
      render: (org) => (
        <Anchor
          size="sm"
          fw={500}
          c="inherit"
          truncate
          display="block"
          renderRoot={(props) => (
            <Link
              to="/organizations/$shortId"
              params={{ shortId: String(org.short_id) }}
              {...props}
            />
          )}
        >
          {org.name}
        </Anchor>
      ),
    },
    {
      key: "type",
      header: "Type",
      sortable: true,
      render: (org) => org.type?.name ?? <None />,
    },
    {
      key: "status",
      header: "Status",
      sortable: true,
      render: (org) => org.status?.name ?? <None />,
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      width: "7rem",
      render: (org) => (
        <Group gap={4} justify="flex-end" wrap="nowrap">
          {canEdit && (
            <Tooltip label="Edit" openDelay={400}>
              <ActionIcon
                variant="subtle"
                color="gray"
                aria-label={`Edit ${org.name}`}
                renderRoot={(props) => (
                  <Link
                    to="/organizations/$shortId/edit"
                    params={{ shortId: String(org.short_id) }}
                    {...props}
                  />
                )}
              >
                <IconPencil aria-hidden size="1rem" stroke={1.75} />
              </ActionIcon>
            </Tooltip>
          )}
          {canArchive && (
            <Tooltip label="Archive" openDelay={400}>
              <ActionIcon
                variant="subtle"
                color="red"
                aria-label={`Archive ${org.name}`}
                onClick={() => {
                  onArchive([org]);
                }}
              >
                <IconArchive aria-hidden size="1rem" stroke={1.75} />
              </ActionIcon>
            </Tooltip>
          )}
        </Group>
      ),
    },
  ];

  return (
    <DataTable
      id="organizations"
      label="Organizations"
      columns={columns}
      rows={organizations}
      rowKey={(o) => o.id}
      sort={sort}
      onSortChange={onSortChange}
      minWidth="48rem"
    />
  );
}
