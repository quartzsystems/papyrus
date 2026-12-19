// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Box,
  Group,
  Text,
  Tooltip,
  UnstyledButton,
} from "@mantine/core";
import {
  IconChevronDown,
  IconChevronRight,
  IconPencil,
  IconTrash,
} from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { DataTable, type Column } from "../components/DataTable";
import { PermissionChecklist } from "./PermissionChecklist";
import {
  BUILT_IN_ORDER,
  BUILT_IN_ROLES,
  GRANTABLE_COUNT,
  type BuiltInRoleKey,
} from "./roles";
import type { CustomRole, Roles } from "./rolesQueries";

function users(count: number) {
  return count === 1 ? "1 user" : `${String(count)} users`;
}

type BuiltIn = Roles["built_in"][number] & { role: BuiltInRoleKey };

/** The built-in roles; a row opens to show its permissions. */
export function BuiltInRolesTable({ roles }: { roles: Roles["built_in"] }) {
  const [open, setOpen] = useState<BuiltInRoleKey | null>(null);
  const rows = roles.filter((r): r is BuiltIn => r.role !== "custom");
  const columns: Column<BuiltIn>[] = [
    {
      key: "name",
      header: "Name",
      // Most powerful first.
      sortValue: (r) => BUILT_IN_ORDER.indexOf(r.role),
      render: ({ role }) => {
        const expanded = open === role;
        const Chevron = expanded ? IconChevronDown : IconChevronRight;
        return (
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
                {BUILT_IN_ROLES[role].label}
              </Text>
            </Group>
          </UnstyledButton>
        );
      },
    },
    {
      key: "description",
      header: "Description",
      sortValue: (r) => BUILT_IN_ROLES[r.role].description,
      render: (r) => BUILT_IN_ROLES[r.role].description,
    },
    {
      key: "users",
      header: "Users",
      align: "right",
      sortValue: (r) => r.user_count,
      render: (r) => users(r.user_count),
    },
  ];
  return (
    <DataTable
      id="built-in-roles"
      label="Built-in roles"
      columns={columns}
      rows={rows}
      rowKey={(r) => r.role}
      highlightOnHover={false}
      renderExpanded={({ role, permissions }) =>
        open === role ? (
          <Box py="sm" id={`role-${role}`}>
            <PermissionChecklist value={permissions} />
          </Box>
        ) : null
      }
    />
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
        No custom roles yet. A custom role has exactly the permissions you
        choose.
      </Text>
    );
  }
  const columns: Column<CustomRole>[] = [
    {
      key: "name",
      header: "Name",
      sortValue: (r) => r.name,
      render: (role) => (
        <Text size="sm" fw={500} truncate>
          {role.name}
        </Text>
      ),
    },
    {
      key: "description",
      header: "Description",
      sortValue: (r) => r.description,
      render: (role) =>
        role.description === "" ? (
          <Text span size="sm" c="dimmed">
            —
          </Text>
        ) : (
          role.description
        ),
    },
    {
      key: "permissions",
      header: "Permissions",
      sortValue: (r) => r.permissions.length,
      render: (role) =>
        `${String(role.permissions.length)} of ${String(GRANTABLE_COUNT)}`,
    },
    {
      key: "users",
      header: "Users",
      sortValue: (r) => r.user_count,
      render: (role) => users(role.user_count),
    },
    {
      key: "actions",
      header: "Actions",
      align: "right",
      render: (role) => (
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
      ),
    },
  ];
  return (
    <DataTable
      id="custom-roles"
      label="Custom roles"
      columns={columns}
      rows={roles}
      rowKey={(r) => r.id}
    />
  );
}
