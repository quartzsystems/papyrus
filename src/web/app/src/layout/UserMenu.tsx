// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Group, Menu, Stack, Text, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconLogout } from "@tabler/icons-react";
import { displayName } from "../auth/displayName";
import { useCurrentUser } from "../auth/guards";
import { useSignOut } from "../auth/logout";
import { UserAvatar } from "../components/UserAvatar";
import classes from "./Header.module.css";

/**
 * The signed-in user at the right of the header. The menu starts with who is
 * signed in (picture, name, email), then the actions.
 */
export function UserMenu() {
  const user = useCurrentUser();
  const name = displayName(user);
  const signOut = useSignOut();
  return (
    <Menu position="bottom-end" offset={0} shadow="md" width="16rem" radius="xs">
      <Menu.Target>
        {/* The visible name is hidden on narrow screens; the label keeps it. */}
        <UnstyledButton className={classes.user} aria-label={name}>
          <UserAvatar user={user} size="sm" />
          <Text span size="sm" fw={500} truncate="end" visibleFrom="sm" className={classes.userName}>
            {name}
          </Text>
          <IconChevronDown aria-hidden size="0.875rem" stroke={1.75} />
        </UnstyledButton>
      </Menu.Target>
      <Menu.Dropdown>
        <Group gap="sm" wrap="nowrap" px="sm" py="xs">
          <UserAvatar user={user} size="md" />
          <Stack gap={0} miw={0}>
            <Text size="sm" fw={500} truncate="end">
              {name}
            </Text>
            <Text size="xs" c="dimmed" truncate="end">
              {user.email}
            </Text>
          </Stack>
        </Group>
        <Menu.Divider />
        <Menu.Item
          leftSection={<IconLogout aria-hidden size="1rem" stroke={1.75} className={classes.menuIcon} />}
          disabled={signOut.isPending}
          onClick={() => {
            signOut.mutate();
          }}
        >
          Sign out
        </Menu.Item>
      </Menu.Dropdown>
    </Menu>
  );
}
