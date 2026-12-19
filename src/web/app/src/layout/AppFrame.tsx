// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, AppShell, Container, rem, Tooltip } from "@mantine/core";
import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react";
import { useMatches } from "@tanstack/react-router";
import { useCallback, useMemo, useState, type ReactNode } from "react";
import { usePermissions } from "../auth/guards";
import { can } from "../auth/permissions";
import classes from "./AppFrame.module.css";
import { Breadcrumbs } from "./Breadcrumbs";
import { Header, HEADER_HEIGHT } from "./Header";
import { AsideContext, type AsideSlot } from "./pageAside";
import { SIDEBARS } from "./sidebars";
import {
  LEFT_SIDEBAR,
  RIGHT_SIDEBAR,
  SIDEBAR_WIDTH,
  SidebarCollapsedContext,
} from "./sidebarState";
import { useResizableSide } from "./useResizableSide";

/**
 * The signed-in layout: the header bar across the top; on pages whose route
 * asks for one (`staticData.sidebar`), a sidebar on the left, hidden on narrow
 * screens for now; then the breadcrumb bar and the page, left-aligned
 * under it; and on pages that put something there (`PageAside`), a sidebar
 * on the right, full height. Each sidebar's inner edge drags to resize it
 * (double-click for the default width); its button, or dragging it narrow,
 * collapses it to icons. Both are remembered in this browser.
 */
export function AppFrame({ children }: { children: ReactNode }) {
  const permissions = usePermissions();
  const fullBleed = useMatches({
    select: (matches) => matches.some((m) => m.staticData.fullBleed === true),
  });
  const name = useMatches({
    select: (matches) => matches.find((m) => m.staticData.sidebar)?.staticData.sidebar,
  });
  const sidebar = name === undefined ? undefined : SIDEBARS[name];
  const showSidebar =
    sidebar !== undefined && (sidebar.requires === undefined || can(permissions, sidebar.requires));
  const left = useResizableSide("sidebar", LEFT_SIDEBAR, "left");
  const right = useResizableSide("aside", RIGHT_SIDEBAR, "right");

  const [asideLabel, setAsideLabel] = useState<string | null>(null);
  const [asideTarget, setAsideTarget] = useState<HTMLElement | null>(null);
  const open = useCallback((label: string) => {
    setAsideLabel(label);
    return () => {
      setAsideLabel((current) => (current === label ? null : current));
    };
  }, []);
  const setRightCollapsed = right.setCollapsed;
  const expand = useCallback(() => {
    setRightCollapsed(false);
  }, [setRightCollapsed]);
  const slot = useMemo<AsideSlot>(
    () => ({ target: asideTarget, collapsed: right.collapsed, expand, open }),
    [asideTarget, right.collapsed, expand, open],
  );
  const resizing = left.resizing || right.resizing;

  return (
    <AsideContext.Provider value={slot}>
      <AppShell
        header={{ height: HEADER_HEIGHT }}
        navbar={
          showSidebar
            ? { width: left.shown, breakpoint: "sm", collapsed: { mobile: true } }
            : undefined
        }
        aside={
          asideLabel !== null
            ? { width: right.shown, breakpoint: "sm", collapsed: { mobile: true } }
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
            <SidebarCollapsedContext.Provider value={left.collapsed}>
              <div className={classes.sidebarScroll} data-collapsed={left.collapsed || undefined}>
                <sidebar.Content />
              </div>
            </SidebarCollapsedContext.Provider>
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label="Resize sidebar"
              tabIndex={0}
              className={classes.sidebarHandle}
              data-active={left.resizing || undefined}
              {...left.handle}
            />
            <SideToggle
              collapsed={left.collapsed}
              side="left"
              noun="sidebar"
              onToggle={() => {
                left.setCollapsed((c) => !c);
              }}
            />
          </AppShell.Navbar>
        )}
        {asideLabel !== null && (
          <AppShell.Aside withBorder={false} className={classes.aside} aria-label={asideLabel}>
            <div
              ref={setAsideTarget}
              className={classes.asideScroll}
              data-collapsed={right.collapsed || undefined}
            />
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label={`Resize ${asideLabel.toLowerCase()}`}
              tabIndex={0}
              className={classes.asideHandle}
              data-active={right.resizing || undefined}
              {...right.handle}
            />
            <SideToggle
              collapsed={right.collapsed}
              side="right"
              noun={asideLabel.toLowerCase()}
              onToggle={() => {
                right.setCollapsed((c) => !c);
              }}
            />
          </AppShell.Aside>
        )}
        <AppShell.Main>
          <Breadcrumbs />
          {fullBleed ? (
            <div className={classes.bleed}>{children}</div>
          ) : (
            <Container fluid px="md" py="md">
              {children}
            </Container>
          )}
        </AppShell.Main>
      </AppShell>
    </AsideContext.Provider>
  );
}

/** The round button half over a sidebar's inner edge that collapses and expands it. */
function SideToggle({
  collapsed,
  side,
  noun,
  onToggle,
}: {
  collapsed: boolean;
  side: "left" | "right";
  noun: string;
  onToggle: () => void;
}) {
  const label = collapsed ? `Expand ${noun}` : `Collapse ${noun}`;
  // The chevron points the way the sidebar will move.
  const pointsLeft = side === "left" ? !collapsed : collapsed;
  return (
    <Tooltip label={label} position={side === "left" ? "right" : "left"} openDelay={300}>
      <ActionIcon
        variant="default"
        radius="xl"
        size="sm"
        className={side === "left" ? classes.sidebarToggle : classes.asideToggle}
        aria-label={label}
        aria-expanded={!collapsed}
        onClick={onToggle}
      >
        {pointsLeft ? (
          <IconChevronLeft aria-hidden size="0.875rem" />
        ) : (
          <IconChevronRight aria-hidden size="0.875rem" />
        )}
      </ActionIcon>
    </Tooltip>
  );
}
