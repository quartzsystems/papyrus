// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { NavLink, Text, Tooltip } from "@mantine/core";
import type { IconHome } from "@tabler/icons-react";
import { Link, type LinkProps } from "@tanstack/react-router";
import classes from "./Sidebar.module.css";
import { useSidebarCollapsed } from "./sidebarState";

/**
 * One sidebar entry: a link with an icon, marked while its page is open. A
 * long name ends in "…". With the sidebar collapsed, only the icon shows, and
 * the name appears beside it on hover.
 */
export function SidebarLink({
  label,
  icon: IconComponent,
  active,
  link,
  count,
}: {
  label: string;
  icon: typeof IconHome;
  active: boolean;
  /** Where it goes, as for `<Link>`. */
  link: LinkProps;
  /** How many things it holds, shown at the right; omitted while unknown. */
  count?: number;
}) {
  const collapsed = useSidebarCollapsed();
  const entry = (
    <NavLink
      label={collapsed ? undefined : label}
      aria-label={collapsed ? label : undefined}
      data-collapsed={collapsed || undefined}
      classNames={{
        body: classes.itemBody,
        label: classes.itemLabel,
        section: classes.itemSection,
      }}
      leftSection={<IconComponent aria-hidden size="1rem" stroke={1.75} />}
      active={active}
      rightSection={
        count === undefined || collapsed ? undefined : (
          <Text span size="xs" c="dimmed">
            {count}
          </Text>
        )
      }
      aria-current={active ? "page" : undefined}
      className={classes.item}
      renderRoot={(props) => <Link {...link} {...props} />}
    />
  );
  return (
    <Tooltip
      label={label}
      position="right"
      disabled={!collapsed}
      openDelay={150}
    >
      {entry}
    </Tooltip>
  );
}
