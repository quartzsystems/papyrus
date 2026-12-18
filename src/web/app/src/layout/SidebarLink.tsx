// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { NavLink } from "@mantine/core";
import type { IconHome } from "@tabler/icons-react";
import { Link, type LinkProps } from "@tanstack/react-router";
import classes from "./Sidebar.module.css";

/** One sidebar entry: a link with an icon, marked while its page is open. */
export function SidebarLink({
  label,
  icon: IconComponent,
  active,
  link,
}: {
  label: string;
  icon: typeof IconHome;
  active: boolean;
  /** Where it goes, as for `<Link>`. */
  link: LinkProps;
}) {
  return (
    <NavLink
      label={label}
      leftSection={<IconComponent aria-hidden size="1rem" stroke={1.75} />}
      active={active}
      aria-current={active ? "page" : undefined}
      className={classes.item}
      renderRoot={(props) => <Link {...link} {...props} />}
    />
  );
}
