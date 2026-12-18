// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Fragment } from "react";
import { Link, type LinkProps, useMatches } from "@tanstack/react-router";
import classes from "./Breadcrumbs.module.css";

/**
 * The bar under the header: the current page's place, one crumb for each route
 * on the way that names one (`staticData.crumb`). Every crumb is a link; the
 * last is the current page.
 */
export function Breadcrumbs() {
  const crumbs = useMatches({
    select: (matches) =>
      matches.flatMap((match) =>
        match.staticData.crumb === undefined
          ? []
          : [
              {
                id: match.id,
                label: match.staticData.crumb,
                // The match's own URL, parameters filled in.
                to: match.pathname as LinkProps["to"],
              },
            ],
      ),
  });
  return (
    <nav aria-label="Breadcrumb" className={classes.bar}>
      <ol className={classes.list}>
        {crumbs.map((crumb, i) => {
          const last = i === crumbs.length - 1;
          return (
            <Fragment key={crumb.id}>
              {i > 0 && (
                <li aria-hidden className={classes.separator}>
                  /
                </li>
              )}
              <li className={classes.crumb}>
                <Link
                  to={crumb.to}
                  className={classes.link}
                  aria-current={last ? "page" : undefined}
                  activeOptions={{ exact: true }}
                >
                  {typeof crumb.label === "string" ? crumb.label : <crumb.label />}
                </Link>
              </li>
            </Fragment>
          );
        })}
      </ol>
    </nav>
  );
}
