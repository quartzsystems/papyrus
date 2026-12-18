// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Avatar, Badge, Group, Table, Text, Tooltip } from "@mantine/core";
import { IconPencil, IconTrash } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { displayName } from "../auth/displayName";
import type { User } from "../auth/session";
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

export function GroupsTable({ groups, users, organizations, canChange, onDelete }: Props) {
  const userById = new Map(users.map((u) => [u.id, u]));
  const orgById = new Map(organizations.map((o) => [o.id, o.name]));
  return (
    <Table.ScrollContainer minWidth="56rem">
      <Table highlightOnHover verticalSpacing="xs" aria-label="Groups">
        <Table.Thead>
          <Table.Tr>
            <Table.Th>Name</Table.Th>
            <Table.Th>Description</Table.Th>
            <Table.Th>Members</Table.Th>
            <Table.Th>Organizations</Table.Th>
            <Table.Th ta="right">Actions</Table.Th>
          </Table.Tr>
        </Table.Thead>
        <Table.Tbody>
          {groups.map((group) => {
            const members = group.member_ids.flatMap((id) => userById.get(id) ?? []);
            const orgNames = group.organization_ids.map(
              (id) => orgById.get(id) ?? "Organization you cannot access",
            );
            const changeable = canChange(group);
            const why = "Only administrators and the group's managers can change it";
            return (
              <Table.Tr key={group.id}>
                <Table.Td>
                  <Text size="sm" fw={500}>
                    {group.name}
                  </Text>
                </Table.Td>
                <Table.Td>{group.description === "" ? <None /> : group.description}</Table.Td>
                <Table.Td>
                  {members.length === 0 ? (
                    <None />
                  ) : (
                    <Tooltip label={members.map(displayName).join(", ")} multiline maw="20rem">
                      <Group gap="xs" wrap="nowrap">
                        <Avatar.Group spacing="xs">
                          {members.slice(0, SHOWN_MEMBERS).map((u) => (
                            <UserAvatar key={u.id} user={u} size="sm" />
                          ))}
                        </Avatar.Group>
                        <Text size="sm">
                          {members.length === 1 ? "1 member" : `${String(members.length)} members`}
                        </Text>
                      </Group>
                    </Tooltip>
                  )}
                </Table.Td>
                <Table.Td>
                  <Group gap="xs" wrap="nowrap">
                    {orgNames.length === 0 ? <None /> : <Text size="sm">{namesSummary(orgNames)}</Text>}
                    {group.auto_add_organizations && (
                      <Tooltip label="New organizations are added automatically">
                        <Badge size="sm" variant="light">
                          Auto
                        </Badge>
                      </Tooltip>
                    )}
                  </Group>
                </Table.Td>
                <Table.Td>
                  <Group gap={4} justify="flex-end" wrap="nowrap">
                    <Tooltip label={changeable ? "Edit" : why} openDelay={changeable ? 400 : 0}>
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
                    <Tooltip label={changeable ? "Delete" : why} openDelay={changeable ? 400 : 0}>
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
                </Table.Td>
              </Table.Tr>
            );
          })}
        </Table.Tbody>
      </Table>
    </Table.ScrollContainer>
  );
}
