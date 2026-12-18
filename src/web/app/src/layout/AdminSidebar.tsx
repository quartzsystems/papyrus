// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { NavLink, Text } from "@mantine/core";
import {
  IconDatabaseExport,
  IconDatabaseImport,
  IconHistory,
  IconSettings,
  IconUserShield,
  IconUsers,
  IconUsersGroup,
} from "@tabler/icons-react";
import { Link, useLocation } from "@tanstack/react-router";
import classes from "./Sidebar.module.css";

interface Item {
  label: string;
  to:
    | "/admin/settings"
    | "/admin/users"
    | "/admin/roles"
    | "/admin/groups"
    | "/admin/activity-logs"
    | "/admin/import"
    | "/admin/export";
  icon: typeof IconSettings;
}

/** The Admin section's pages, in order. Adding one is one line here. */
const ITEMS: readonly Item[] = [
  { label: "Settings", to: "/admin/settings", icon: IconSettings },
  { label: "Users", to: "/admin/users", icon: IconUsers },
  { label: "Roles", to: "/admin/roles", icon: IconUserShield },
  { label: "Groups", to: "/admin/groups", icon: IconUsersGroup },
  { label: "Activity Logs", to: "/admin/activity-logs", icon: IconHistory },
  { label: "Import Data", to: "/admin/import", icon: IconDatabaseImport },
  { label: "Export Data", to: "/admin/export", icon: IconDatabaseExport },
];

export function AdminSidebar() {
  const pathname = useLocation({ select: (location) => location.pathname });
  return (
    <>
      <Text component="h2" className={classes.heading}>
        Admin
      </Text>
      {ITEMS.map(({ label, to, icon: Icon }) => {
        const active = pathname === to || pathname.startsWith(`${to}/`);
        return (
          <NavLink
            key={to}
            label={label}
            leftSection={<Icon aria-hidden size="1rem" stroke={1.75} />}
            active={active}
            aria-current={active ? "page" : undefined}
            className={classes.item}
            renderRoot={(props) => <Link to={to} {...props} />}
          />
        );
      })}
    </>
  );
}
