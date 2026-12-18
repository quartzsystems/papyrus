// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Group, Stack, Text, Tooltip, UnstyledButton } from "@mantine/core";
import { IconClock, IconStarFilled } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { OrganizationAvatar } from "./OrganizationAvatar";
import type { Shortcut } from "./queries";
import classes from "./Shortcuts.module.css";

function Tile({ org }: { org: Shortcut }) {
  return (
    <Tooltip label={org.name} openDelay={400}>
      <li className={classes.tile}>
        <UnstyledButton
          className={classes.link}
          renderRoot={(props) => (
            <Link to="/organizations/$shortId" params={{ shortId: String(org.short_id) }} {...props} />
          )}
        >
          <Stack gap={6} align="center">
            <OrganizationAvatar name={org.name} logoUrl={org.logo_url} />
            <Text size="xs" ta="center" truncate w="100%">
              {org.name}
            </Text>
          </Stack>
        </UnstyledButton>
      </li>
    </Tooltip>
  );
}

/** A titled row of organizations, such as Recents. */
export function ShortcutSection({
  title,
  icon,
  organizations,
  empty,
}: {
  title: string;
  icon: ReactNode;
  organizations: readonly Shortcut[];
  empty: string;
}) {
  return (
    <Stack component="section" aria-label={title} gap="sm">
      <Group gap="xs">
        {icon}
        <Text component="h2" size="md" fw={600}>
          {title}
        </Text>
      </Group>
      {organizations.length === 0 ? (
        <Text size="sm" c="dimmed">
          {empty}
        </Text>
      ) : (
        <Group component="ul" gap="sm" m={0} p={0} style={{ listStyle: "none" }}>
          {organizations.map((org) => (
            <Tile key={org.id} org={org} />
          ))}
        </Group>
      )}
    </Stack>
  );
}

export function RecentsIcon() {
  return <IconClock aria-hidden size="1.125rem" stroke={1.75} />;
}

export function FavoritesIcon() {
  return <IconStarFilled aria-hidden size="1.125rem" color="var(--mantine-primary-color-filled)" />;
}
