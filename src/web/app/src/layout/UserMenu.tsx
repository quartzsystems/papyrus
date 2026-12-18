// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Menu, Text, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconLogout, IconUser } from "@tabler/icons-react";
import { displayName } from "../auth/displayName";
import { useCurrentUser } from "../auth/guards";
import { useSignOut } from "../auth/logout";
import classes from "./Header.module.css";

/** The signed-in user at the right of the header, with the sign-out menu. */
export function UserMenu() {
  const user = useCurrentUser();
  const name = displayName(user);
  const signOut = useSignOut();
  return (
    <Menu position="bottom-end" shadow="md" width="14rem">
      <Menu.Target>
        {/* The visible name is hidden on narrow screens; the label keeps it. */}
        <UnstyledButton className={classes.user} aria-label={name}>
          <IconUser aria-hidden size="1.25rem" stroke={1.75} />
          <Text span size="sm" fw={500} truncate="end" visibleFrom="sm" className={classes.userName}>
            {name}
          </Text>
          <IconChevronDown aria-hidden size="0.875rem" stroke={1.75} />
        </UnstyledButton>
      </Menu.Target>
      <Menu.Dropdown>
        <Menu.Label>{name}</Menu.Label>
        <Menu.Item
          leftSection={<IconLogout aria-hidden size="1rem" stroke={1.75} />}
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
