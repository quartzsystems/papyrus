// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Box, Group, Table, Text, Tooltip, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconChevronRight, IconPencil, IconTrash } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { Fragment, useState } from "react";
import { PermissionChecklist } from "./PermissionChecklist";
import { BUILT_IN_ROLES, GRANTABLE_COUNT, type BuiltInRoleKey } from "./roles";
import type { CustomRole, Roles } from "./rolesQueries";

function users(count: number) {
  return count === 1 ? "1 user" : `${String(count)} users`;
}

/** The built-in roles; a row opens to show its permissions. */
export function BuiltInRolesTable({ roles }: { roles: Roles["built_in"] }) {
  const [open, setOpen] = useState<BuiltInRoleKey | null>(null);
  return (
    <Table.ScrollContainer minWidth="40rem">
      <Table verticalSpacing="xs" aria-label="Built-in roles">
        <Table.Thead>
          <Table.Tr>
            <Table.Th>Name</Table.Th>
            <Table.Th>Description</Table.Th>
            <Table.Th ta="right">Users</Table.Th>
          </Table.Tr>
        </Table.Thead>
        <Table.Tbody>
          {roles.map(({ role, permissions, user_count }) => {
            if (role === "custom") return null;
            const { label, description } = BUILT_IN_ROLES[role];
            const expanded = open === role;
            const Chevron = expanded ? IconChevronDown : IconChevronRight;
            return (
              <Fragment key={role}>
                <Table.Tr>
                  <Table.Td>
                    <UnstyledButton
                      aria-expanded={expanded}
                      aria-controls={`role-${role}`}
                      onClick={() => {
                        setOpen(expanded ? null : role);
                      }}
                    >
                      <Group gap="xs" wrap="nowrap">
                        <Chevron aria-hidden size="1rem" stroke={1.75} />
                        <Text size="sm" fw={500}>
                          {label}
                        </Text>
                      </Group>
                    </UnstyledButton>
                  </Table.Td>
                  <Table.Td>{description}</Table.Td>
                  <Table.Td ta="right">{users(user_count)}</Table.Td>
                </Table.Tr>
                {expanded && (
                  <Table.Tr id={`role-${role}`}>
                    <Table.Td colSpan={3}>
                      <Box py="sm">
                        <PermissionChecklist value={permissions} />
                      </Box>
                    </Table.Td>
                  </Table.Tr>
                )}
              </Fragment>
            );
          })}
        </Table.Tbody>
      </Table>
    </Table.ScrollContainer>
  );
}

/** The custom roles, with edit and delete. */
export function CustomRolesTable({
  roles,
  onDelete,
}: {
  roles: readonly CustomRole[];
  onDelete: (role: CustomRole) => void;
}) {
  if (roles.length === 0) {
    return (
      <Text size="sm" c="dimmed">
        No custom roles yet. A custom role has exactly the permissions you choose.
      </Text>
    );
  }
  return (
    <Table.ScrollContainer minWidth="40rem">
      <Table highlightOnHover verticalSpacing="xs" aria-label="Custom roles">
        <Table.Thead>
          <Table.Tr>
            <Table.Th>Name</Table.Th>
            <Table.Th>Description</Table.Th>
            <Table.Th>Permissions</Table.Th>
            <Table.Th>Users</Table.Th>
            <Table.Th ta="right">Actions</Table.Th>
          </Table.Tr>
        </Table.Thead>
        <Table.Tbody>
          {roles.map((role) => (
            <Table.Tr key={role.id}>
              <Table.Td>
                <Text size="sm" fw={500}>
                  {role.name}
                </Text>
              </Table.Td>
              <Table.Td>
                {role.description === "" ? (
                  <Text span size="sm" c="dimmed">
                    —
                  </Text>
                ) : (
                  role.description
                )}
              </Table.Td>
              <Table.Td>
                {role.permissions.length} of {GRANTABLE_COUNT}
              </Table.Td>
              <Table.Td>{users(role.user_count)}</Table.Td>
              <Table.Td>
                <Group gap={4} justify="flex-end" wrap="nowrap">
                  <Tooltip label="Edit" openDelay={400}>
                    <ActionIcon
                      variant="subtle"
                      color="gray"
                      aria-label={`Edit ${role.name}`}
                      renderRoot={(props) => (
                        <Link
                          to="/admin/roles/$shortId/edit"
                          params={{ shortId: String(role.short_id) }}
                          {...props}
                        />
                      )}
                    >
                      <IconPencil aria-hidden size="1rem" stroke={1.75} />
                    </ActionIcon>
                  </Tooltip>
                  <Tooltip label="Delete" openDelay={400}>
                    <ActionIcon
                      variant="subtle"
                      color="red"
                      aria-label={`Delete ${role.name}`}
                      onClick={() => {
                        onDelete(role);
                      }}
                    >
                      <IconTrash aria-hidden size="1rem" stroke={1.75} />
                    </ActionIcon>
                  </Tooltip>
                </Group>
              </Table.Td>
            </Table.Tr>
          ))}
        </Table.Tbody>
      </Table>
    </Table.ScrollContainer>
  );
}
