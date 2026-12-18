// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { AppShell, Container, rem } from "@mantine/core";
import { useMatches } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { usePermissions } from "../auth/guards";
import { can } from "../auth/permissions";
import classes from "./AppFrame.module.css";
import { Breadcrumbs } from "./Breadcrumbs";
import { Header, HEADER_HEIGHT } from "./Header";
import { SIDEBARS } from "./sidebars";

/** Width of the sidebar, in pixels (Mantine converts it to rem). */
export const SIDEBAR_WIDTH = 240;

/**
 * The signed-in layout: the header bar across the top; on pages whose route
 * asks for one (`staticData.sidebar`), a sidebar on the left, hidden on narrow
 * screens for now; then the breadcrumb bar and the page, left-aligned
 * under it.
 */
export function AppFrame({ children }: { children: ReactNode }) {
  const permissions = usePermissions();
  const name = useMatches({
    select: (matches) => matches.find((m) => m.staticData.sidebar)?.staticData.sidebar,
  });
  const sidebar = name === undefined ? undefined : SIDEBARS[name];
  const showSidebar =
    sidebar !== undefined && (sidebar.requires === undefined || can(permissions, sidebar.requires));
  return (
    <AppShell
      header={{ height: HEADER_HEIGHT }}
      navbar={
        showSidebar
          ? { width: SIDEBAR_WIDTH, breakpoint: "sm", collapsed: { mobile: true } }
          : undefined
      }
      className={classes.app}
      __vars={{ "--papyrus-sidebar-width": rem(SIDEBAR_WIDTH) }}
    >
      <AppShell.Header withBorder={false} className={classes.header}>
        <Header />
      </AppShell.Header>
      {showSidebar && (
        <AppShell.Navbar withBorder={false} className={classes.sidebar} aria-label="Sidebar">
          <sidebar.Content />
        </AppShell.Navbar>
      )}
      <AppShell.Main>
        <Breadcrumbs />
        <Container fluid px="md" py="md">
          {children}
        </Container>
      </AppShell.Main>
    </AppShell>
  );
}
