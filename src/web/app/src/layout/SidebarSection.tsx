// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Collapse, Divider, UnstyledButton } from "@mantine/core";
import { useLocalStorage } from "@mantine/hooks";
import { IconChevronDown } from "@tabler/icons-react";
import { useId, type ReactNode } from "react";
import classes from "./Sidebar.module.css";
import { useSidebarCollapsed } from "./sidebarState";

/**
 * A titled group of sidebar entries. The arrow on the right collapses it;
 * whether it is collapsed is remembered in this browser, by `id`. With the
 * whole sidebar collapsed to icons, a rule stands in for the title and every
 * entry shows.
 */
export function SidebarSection({
  id,
  title,
  level = 3,
  children,
}: {
  id: string;
  title: string;
  /** The heading level: 2 for a sidebar's own title, such as Admin. */
  level?: 2 | 3;
  children: ReactNode;
}) {
  const Heading = level === 2 ? "h2" : "h3";
  const [collapsed, setCollapsed] = useLocalStorage({
    key: `papyrus.sidebar.${id}.collapsed`,
    defaultValue: false,
    getInitialValueInEffect: false,
  });
  const contentId = useId();
  const iconsOnly = useSidebarCollapsed();
  if (iconsOnly) {
    return (
      <>
        <Divider my="xs" mx="xs" aria-label={title} role="separator" />
        {children}
      </>
    );
  }
  return (
    <>
      <Heading className={classes.sectionHeading}>
        <UnstyledButton
          className={classes.sectionToggle}
          aria-expanded={!collapsed}
          aria-controls={contentId}
          onClick={() => {
            setCollapsed((c) => !c);
          }}
        >
          <span>{title}</span>
          <IconChevronDown
            aria-hidden
            size="0.875rem"
            stroke={2}
            className={classes.chevron}
            data-collapsed={collapsed || undefined}
          />
        </UnstyledButton>
      </Heading>
      <Collapse expanded={!collapsed} id={contentId}>
        {children}
      </Collapse>
    </>
  );
}
