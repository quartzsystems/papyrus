// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Group, Table, Text, Tooltip } from "@mantine/core";
import { IconPencil, IconTrash } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCurrentUser } from "../auth/guards";
import { displayName } from "../auth/displayName";
import type { User } from "../auth/session";
import { UserAvatar } from "../components/UserAvatar";
import { ROLE_LABELS } from "./roles";

const LAST_LOGIN = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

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
  onDelete: (user: User) => void;
}

export function UsersTable({ users, onDelete }: Props) {
  const me = useCurrentUser();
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
                <Table.Td>{ROLE_LABELS[user.role]}</Table.Td>
                {/* Groups and MFA do not exist yet. */}
                <Table.Td>
                  <None />
                </Table.Td>
                {/* Everyone can see every organization until per-organization access exists. */}
                <Table.Td>All Organizations</Table.Td>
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
                    <Tooltip label="Edit" openDelay={400}>
                      <ActionIcon
                        renderRoot={(props) => (
                          <Link to="/admin/users/$shortId/edit" params={{ shortId: String(user.short_id) }} {...props} />
                        )}
                        variant="subtle"
                        color="gray"
                        aria-label={`Edit ${name}`}
                      >
                        <IconPencil aria-hidden size="1rem" stroke={1.75} />
                      </ActionIcon>
                    </Tooltip>
                    <Tooltip
                      label={isMe ? "You cannot delete your own account" : "Delete"}
                      openDelay={isMe ? 0 : 400}
                    >
                      <ActionIcon
                        variant="subtle"
                        color="red"
                        aria-label={`Delete ${name}`}
                        disabled={isMe}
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
