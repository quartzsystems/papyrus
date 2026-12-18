// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Group, Table, Text, Tooltip } from "@mantine/core";
import { IconPencil, IconTrash } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCan, useCurrentUser } from "../auth/guards";
import { displayName } from "../auth/displayName";
import type { User } from "../auth/session";
import { UserAvatar } from "../components/UserAvatar";
import type { Group as UserGroup } from "./groupsQueries";
import { namesSummary } from "./options";
import type { Organization } from "./organizationsQuery";
import { BUILT_IN_ROLES } from "./roles";
import type { Roles } from "./rolesQueries";

const LAST_LOGIN = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

const LOCKED = "Only administrators can change administrators";

/** Shown where Papyrus has nothing to show yet. */
function None() {
  return (
    <Text span size="sm" c="dimmed">
      —
    </Text>
  );
}

interface Props {
  users: readonly User[];
  roles: Roles;
  groups: readonly UserGroup[];
  organizations: readonly Organization[];
  onDelete: (user: User) => void;
}

export function UsersTable({ users, roles, groups, organizations, onDelete }: Props) {
  const me = useCurrentUser();
  const canManageAdmins = useCan("administrators.manage");
  const groupById = new Map(groups.map((g) => [g.id, g]));
  const orgName = new Map(organizations.map((o) => [o.id, o.name]));
  const roleLabel = (user: User) =>
    user.role === "custom"
      ? (roles.custom.find((r) => r.id === user.custom_role_id)?.name ?? "Custom role")
      : BUILT_IN_ROLES[user.role].label;
  /** Organizations given directly and through groups, by name. */
  const organizationNames = (user: User) => {
    const ids = new Set(user.organization_ids);
    for (const id of user.group_ids) {
      for (const org of groupById.get(id)?.organization_ids ?? []) ids.add(org);
    }
    return [...ids].map((id) => orgName.get(id) ?? "Organization you cannot access").sort();
  };
  return (
    <Table.ScrollContainer minWidth="56rem">
      <Table highlightOnHover verticalSpacing="xs" aria-label="Users">
        <Table.Thead>
          <Table.Tr>
            <Table.Th>Name</Table.Th>
            <Table.Th>Email</Table.Th>
            <Table.Th>Role</Table.Th>
            <Table.Th>Groups</Table.Th>
            <Table.Th>Organizations</Table.Th>
            <Table.Th>MFA</Table.Th>
            <Table.Th>Last Login</Table.Th>
            <Table.Th ta="right">Actions</Table.Th>
          </Table.Tr>
        </Table.Thead>
        <Table.Tbody>
          {users.map((user) => {
            const name = displayName(user);
            const isMe = user.id === me.id;
            const locked = user.role === "admin" && !canManageAdmins;
            const groupNames = user.group_ids.flatMap((id) => groupById.get(id)?.name ?? []);
            const orgs = organizationNames(user);
            return (
              <Table.Tr key={user.id}>
                <Table.Td>
                  <Group gap="sm" wrap="nowrap">
                    <UserAvatar user={user} size="sm" />
                    <Text size="sm" fw={500}>
                      {name}
                    </Text>
                  </Group>
                </Table.Td>
                <Table.Td>{user.email}</Table.Td>
                <Table.Td>{roleLabel(user)}</Table.Td>
                <Table.Td>
                  {groupNames.length === 0 ? (
                    <None />
                  ) : (
                    <Tooltip label={groupNames.join(", ")} disabled={groupNames.length <= 2}>
                      <Text span size="sm">
                        {namesSummary(groupNames)}
                      </Text>
                    </Tooltip>
                  )}
                </Table.Td>
                <Table.Td>
                  {user.role === "admin" || user.all_organizations ? (
                    "All Organizations"
                  ) : orgs.length === 0 ? (
                    <Text span size="sm" c="dimmed">
                      None
                    </Text>
                  ) : (
                    <Tooltip label={orgs.join(", ")} disabled={orgs.length <= 2} multiline maw="20rem">
                      <Text span size="sm">
                        {namesSummary(orgs)}
                      </Text>
                    </Tooltip>
                  )}
                </Table.Td>
                {/* MFA does not exist yet. */}
                <Table.Td>
                  <Text span size="sm" c="dimmed">
                    Off
                  </Text>
                </Table.Td>
                <Table.Td>
                  {user.last_login_at === null ? (
                    <Text span size="sm" c="dimmed">
                      Never
                    </Text>
                  ) : (
                    LAST_LOGIN.format(new Date(user.last_login_at))
                  )}
                </Table.Td>
                <Table.Td>
                  <Group gap={4} justify="flex-end" wrap="nowrap">
                    <Tooltip label={locked ? LOCKED : "Edit"} openDelay={locked ? 0 : 400}>
                      <ActionIcon
                        variant="subtle"
                        color="gray"
                        aria-label={`Edit ${name}`}
                        disabled={locked}
                        renderRoot={(props) =>
                          locked ? (
                            <button type="button" {...props} />
                          ) : (
                            <Link
                              to="/admin/users/$shortId/edit"
                              params={{ shortId: String(user.short_id) }}
                              {...props}
                            />
                          )
                        }
                      >
                        <IconPencil aria-hidden size="1rem" stroke={1.75} />
                      </ActionIcon>
                    </Tooltip>
                    <Tooltip
                      label={isMe ? "You cannot delete your own account" : locked ? LOCKED : "Delete"}
                      openDelay={isMe || locked ? 0 : 400}
                    >
                      <ActionIcon
                        variant="subtle"
                        color="red"
                        aria-label={`Delete ${name}`}
                        disabled={isMe || locked}
                        onClick={() => {
                          onDelete(user);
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
