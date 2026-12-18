// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Group, Menu, Modal, Stack, Text, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconDevices, IconKey, IconLogout } from "@tabler/icons-react";
import { useState } from "react";
import { displayName } from "../auth/displayName";
import { useCurrentUser } from "../auth/guards";
import { useSignOut } from "../auth/logout";
import { ChangePasswordForm } from "../components/ChangePasswordForm";
import { UserAvatar } from "../components/UserAvatar";
import classes from "./Header.module.css";
import { SessionsModal } from "./SessionsModal";

/**
 * The signed-in user at the right of the header. The menu starts with who is
 * signed in (picture, name, email), then the actions.
 */
export function UserMenu() {
  const user = useCurrentUser();
  const name = displayName(user);
  const signOut = useSignOut();
  const [changing, setChanging] = useState(false);
  const [listing, setListing] = useState(false);
  const close = () => {
    setChanging(false);
  };
  return (
    <>
    <Menu position="bottom-end" offset={0} shadow="md" width="16rem">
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
          leftSection={<IconKey aria-hidden size="1rem" stroke={1.75} className={classes.menuIcon} />}
          onClick={() => {
            setChanging(true);
          }}
        >
          Change password
        </Menu.Item>
        <Menu.Item
          leftSection={<IconDevices aria-hidden size="1rem" stroke={1.75} className={classes.menuIcon} />}
          onClick={() => {
            setListing(true);
          }}
        >
          Sessions
        </Menu.Item>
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
    <Modal opened={changing} onClose={close} title="Change Password" centered>
      <Stack gap="md">
        <Text size="sm" c="dimmed">
          You stay signed in here; your other sessions are signed out.
        </Text>
        <ChangePasswordForm
          currentPassword={null}
          mfa={user.mfa_enabled}
          submitLabel="Change Password"
          onChanged={close}
          onCancel={close}
        />
      </Stack>
    </Modal>
    <SessionsModal
      opened={listing}
      onClose={() => {
        setListing(false);
      }}
    />
    </>
  );
}
