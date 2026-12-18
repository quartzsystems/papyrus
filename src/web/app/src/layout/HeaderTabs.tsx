// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Link, useLocation } from "@tanstack/react-router";
import { usePermissions } from "../auth/guards";
import { can, type Permission } from "../auth/permissions";
import classes from "./Header.module.css";

interface Tab {
  label: string;
  to: "/dashboard" | "/organizations" | "/admin";
  /** Shown only to users with this permission. */
  requires?: Permission;
}

/** The main tabs, in order. Adding a section is one line here. */
export const TABS: readonly Tab[] = [
  { label: "Dashboard", to: "/dashboard" },
  { label: "Organizations", to: "/organizations" },
  { label: "Admin", to: "/admin", requires: "admin.access" },
];

/** A tab is active on its own path and every path below it. */
export function isActiveTab(tab: Pick<Tab, "to">, pathname: string): boolean {
  return pathname === tab.to || pathname.startsWith(`${tab.to}/`);
}

export function HeaderTabs() {
  const permissions = usePermissions();
  const pathname = useLocation({ select: (location) => location.pathname });
  const tabs = TABS.filter((tab) => tab.requires === undefined || can(permissions, tab.requires));
  return (
    <nav aria-label="Main" className={classes.tabs}>
      {tabs.map((tab) => {
        const active = isActiveTab(tab, pathname);
        return (
          <Link
            key={tab.to}
            to={tab.to}
            className={classes.tab}
            data-active={active || undefined}
            aria-current={active ? "page" : undefined}
            activeProps={{}}
          >
            {tab.label}
          </Link>
        );
      })}
    </nav>
  );
}
