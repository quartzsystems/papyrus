// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Avatar, Badge, Group, Text, Tooltip } from "@mantine/core";
import { IconPencil, IconTrash } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { displayName } from "../auth/displayName";
import type { User } from "../auth/session";
import { DataTable, type Column } from "../components/DataTable";
import { UserAvatar } from "../components/UserAvatar";
import type { Group as UserGroup } from "./groupsQueries";
import { namesSummary } from "./options";
import type { Organization } from "./organizationsQuery";

const SHOWN_MEMBERS = 4;

function None() {
  return (
    <Text span size="sm" c="dimmed">
      —
    </Text>
  );
}

interface Props {
  groups: readonly UserGroup[];
  users: readonly User[];
  organizations: readonly Organization[];
  /** Whether you may edit or delete the group. */
  canChange: (group: UserGroup) => boolean;
  onDelete: (group: UserGroup) => void;
}

export function GroupsTable({
  groups,
  users,
  organizations,
  canChange,
  onDelete,
}: Props) {
  const userById = new Map(users.map((u) => [u.id, u]));
  const orgById = new Map(organizations.map((o) => [o.id, o.name]));
  const members = (group: UserGroup) =>
    group.member_ids.flatMap((id) => userById.get(id) ?? []);
  const orgNames = (group: UserGroup) =>
    group.organization_ids.map(
      (id) => orgById.get(id) ?? "Organization you cannot access",
    );
  const why = "Only administrators and the group's managers can change it";

  const columns: Column<UserGroup>[] = [
    {
      key: "name",
      header: "Name",
      sortValue: (g) => g.name,
      render: (group) => (
        <Text size="sm" fw={500} truncate>
          {group.name}
        </Text>
      ),
    },
    {
      key: "description",
      header: "Description",
      sortValue: (g) => g.description,
      render: (group) =>
        group.description === "" ? <None /> : group.description,
    },
    {
      key: "members",
      header: "Members",
      sortValue: (g) => members(g).length,
      render: (group) => {
        const list = members(group);
        return list.length === 0 ? (
          <None />
        ) : (
          <Tooltip
            label={list.map(displayName).join(", ")}
            multiline
            maw="20rem"
          >
            <Group gap="xs" wrap="nowrap">
              <Avatar.Group spacing="xs">
                {list.slice(0, SHOWN_MEMBERS).map((u) => (
                  <UserAvatar key={u.id} user={u} size="sm" />
                ))}
              </Avatar.Group>
              <Text size="sm">
                {list.length === 1
                  ? "1 member"
                  : `${String(list.length)} members`}
              </Text>
            </Group>
          </Tooltip>
        );
      },
    },
    {
      key: "organizations",
      header: "Organizations",
      sortValue: (g) => orgNames(g).sort().join(", "),
      render: (group) => {
        const names = orgNames(group);
        return (
          <Group gap="xs" wrap="nowrap">
            {names.length === 0 ? (
              <None />
            ) : (
              <Text size="sm">{namesSummary(names)}</Text>
            )}
            {group.auto_add_organizations && (
              <Tooltip label="New organizations are added automatically">
                <Badge size="sm" variant="light">
                  Auto
                </Badge>
              </Tooltip>
            )}
          </Group>
        );
      },
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (group) => {
        const changeable = canChange(group);
        return (
          <Group gap={4} justify="flex-end" wrap="nowrap">
            <Tooltip
              label={changeable ? "Edit" : why}
              openDelay={changeable ? 400 : 0}
            >
              <ActionIcon
                variant="subtle"
                color="gray"
                aria-label={`Edit ${group.name}`}
                disabled={!changeable}
                renderRoot={(props) =>
                  changeable ? (
                    <Link
                      to="/admin/groups/$shortId/edit"
                      params={{ shortId: String(group.short_id) }}
                      {...props}
                    />
                  ) : (
                    <button type="button" {...props} />
                  )
                }
              >
                <IconPencil aria-hidden size="1rem" stroke={1.75} />
              </ActionIcon>
            </Tooltip>
            <Tooltip
              label={changeable ? "Delete" : why}
              openDelay={changeable ? 400 : 0}
            >
              <ActionIcon
                variant="subtle"
                color="red"
                aria-label={`Delete ${group.name}`}
                disabled={!changeable}
                onClick={() => {
                  onDelete(group);
                }}
              >
                <IconTrash aria-hidden size="1rem" stroke={1.75} />
              </ActionIcon>
            </Tooltip>
          </Group>
        );
      },
    },
  ];

  return (
    <DataTable
      id="groups"
      label="Groups"
      columns={columns}
      rows={groups}
      rowKey={(g) => g.id}
      minWidth="56rem"
    />
  );
}
