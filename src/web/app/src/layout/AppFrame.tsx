// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, AppShell, Container, rem, Tooltip } from "@mantine/core";
import { useLocalStorage } from "@mantine/hooks";
import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react";
import { useMatches } from "@tanstack/react-router";
import { useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { usePermissions } from "../auth/guards";
import { can } from "../auth/permissions";
import classes from "./AppFrame.module.css";
import { Breadcrumbs } from "./Breadcrumbs";
import { Header, HEADER_HEIGHT } from "./Header";
import { SIDEBARS } from "./sidebars";
import {
  resizedSidebar,
  SIDEBAR_COLLAPSED_WIDTH,
  SIDEBAR_WIDTH,
  SidebarCollapsedContext,
} from "./sidebarState";

const KEY_STEP = 16;

/**
 * The signed-in layout: the header bar across the top; on pages whose route
 * asks for one (`staticData.sidebar`), a sidebar on the left, hidden on narrow
 * screens for now; then the breadcrumb bar and the page, left-aligned
 * under it. The sidebar's edge drags to resize it (double-click for the
 * default width); its button, or dragging it narrow, collapses it to icons.
 * Both are remembered in this browser.
 */
export function AppFrame({ children }: { children: ReactNode }) {
  const permissions = usePermissions();
  const name = useMatches({
    select: (matches) => matches.find((m) => m.staticData.sidebar)?.staticData.sidebar,
  });
  const sidebar = name === undefined ? undefined : SIDEBARS[name];
  const showSidebar =
    sidebar !== undefined && (sidebar.requires === undefined || can(permissions, sidebar.requires));
  const [width, setWidth] = useLocalStorage({
    key: "papyrus.sidebar.width",
    defaultValue: SIDEBAR_WIDTH,
    getInitialValueInEffect: false,
  });
  const [collapsed, setCollapsed] = useLocalStorage({
    key: "papyrus.sidebar.collapsed",
    defaultValue: false,
    getInitialValueInEffect: false,
  });
  const [resizing, setResizing] = useState(false);
  const shown = collapsed ? SIDEBAR_COLLAPSED_WIDTH : width;

  const resizeTo = (next: number) => {
    const r = resizedSidebar(next);
    setCollapsed(r.collapsed);
    if (r.width !== null) setWidth(r.width);
  };

  const startResize = (event: PointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    const startX = event.clientX;
    const start = shown;
    setResizing(true);
    const move = (e: globalThis.PointerEvent) => {
      resizeTo(start + e.clientX - startX);
    };
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
      setResizing(false);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
  };

  const resizeByKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === "ArrowLeft" ? -KEY_STEP : event.key === "ArrowRight" ? KEY_STEP : 0;
    if (step === 0) return;
    event.preventDefault();
    resizeTo(shown + step);
  };

  return (
    <AppShell
      header={{ height: HEADER_HEIGHT }}
      navbar={
        showSidebar
          ? { width: shown, breakpoint: "sm", collapsed: { mobile: true } }
          : undefined
      }
      transitionDuration={resizing ? 0 : 150}
      className={classes.app}
      data-resizing={resizing || undefined}
      __vars={{ "--papyrus-sidebar-width": rem(SIDEBAR_WIDTH) }}
    >
      <AppShell.Header withBorder={false} className={classes.header}>
        <Header />
      </AppShell.Header>
      {showSidebar && (
        <AppShell.Navbar withBorder={false} className={classes.sidebar} aria-label="Sidebar">
          <SidebarCollapsedContext.Provider value={collapsed}>
            <div className={classes.sidebarScroll} data-collapsed={collapsed || undefined}>
              <sidebar.Content />
            </div>
          </SidebarCollapsedContext.Provider>
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label="Resize sidebar"
            aria-valuenow={shown}
            tabIndex={0}
            className={classes.sidebarHandle}
            data-active={resizing || undefined}
            onPointerDown={startResize}
            onKeyDown={resizeByKey}
            onDoubleClick={() => {
              setCollapsed(false);
              setWidth(SIDEBAR_WIDTH);
            }}
          />
          <Tooltip label={collapsed ? "Expand sidebar" : "Collapse sidebar"} position="right" openDelay={300}>
            <ActionIcon
              variant="default"
              radius="xl"
              size="sm"
              className={classes.sidebarToggle}
              aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
              aria-expanded={!collapsed}
              onClick={() => {
                setCollapsed((c) => !c);
              }}
            >
              {collapsed ? (
                <IconChevronRight aria-hidden size="0.875rem" />
              ) : (
                <IconChevronLeft aria-hidden size="0.875rem" />
              )}
            </ActionIcon>
          </Tooltip>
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
