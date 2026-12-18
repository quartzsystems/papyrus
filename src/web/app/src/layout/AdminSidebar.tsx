// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { NavLink, Text } from "@mantine/core";
import { Link, useLocation } from "@tanstack/react-router";
import { adminPagesFor } from "../admin/pages";
import { usePermissions } from "../auth/guards";
import classes from "./Sidebar.module.css";

export function AdminSidebar() {
  const pathname = useLocation({ select: (location) => location.pathname });
  const pages = adminPagesFor(usePermissions());
  return (
    <>
      <Text component="h2" className={classes.heading}>
        Admin
      </Text>
      {pages.map(({ label, to, icon: Icon }) => {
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
