// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Link } from "@tanstack/react-router";
import { HOME_PATH } from "../auth/redirect";
import { Logo } from "../components/Logo";
import { PRODUCT_NAME } from "../components/usePageTitle";
import classes from "./Header.module.css";

/** The logo at the left of the header; the mark alone on narrow screens. */
export function Brand() {
  return (
    <Link to={HOME_PATH} className={classes.brand} aria-label={`${PRODUCT_NAME} dashboard`}>
      <Logo h="1.75rem" visibleFrom="sm" />
      <Logo variant="mark" h="1.75rem" hiddenFrom="sm" />
    </Link>
  );
}
