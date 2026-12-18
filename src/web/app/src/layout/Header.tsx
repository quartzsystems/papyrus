// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Brand } from "./Brand";
import classes from "./Header.module.css";
import { HeaderTabs } from "./HeaderTabs";
import { UserMenu } from "./UserMenu";

/** Height of the header bar, in pixels (Mantine converts it to rem). */
export const HEADER_HEIGHT = 48;

/**
 * Brand, tabs, spacer, user: one line, never wrapping. From `sm` up the brand
 * takes the sidebar's width, so the tabs start where the sidebar ends on every
 * page, with a sidebar or without.
 */
export function Header() {
  return (
    <div className={classes.bar}>
      <div className={classes.brandArea}>
        <Brand />
      </div>
      <HeaderTabs />
      <div className={classes.spacer} />
      <UserMenu />
    </div>
  );
}
