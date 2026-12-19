// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Fragment, type ComponentType } from "react";
import { Link, type LinkProps, useMatches } from "@tanstack/react-router";
import classes from "./Breadcrumbs.module.css";

/** A crumb a page adds after its own, such as the folder it shows. */
export interface TrailCrumb {
  label: string;
  /** The search of its link, on the page's own address. */
  search: Record<string, string>;
}

interface Crumb {
  id: string;
  label: string | ComponentType;
  to: LinkProps["to"];
  search?: Record<string, string>;
}

/**
 * The bar under the header: the current page's place, one crumb for each route
 * on the way that names one (`staticData.crumb`), then any the current page
 * adds (`staticData.useCrumbTrail`). Every crumb is a link; the last is the
 * current page.
 */
export function Breadcrumbs() {
  const matches = useMatches({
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
                useTrail: match.staticData.useCrumbTrail,
              },
            ],
      ),
  });
  const crumbs: Crumb[] = matches.map(({ id, label, to }) => ({ id, label, to }));
  const last = matches.at(-1);
  return (
    <nav aria-label="Breadcrumb" className={classes.bar}>
      <ol className={classes.list}>
        {last?.useTrail === undefined ? (
          <Crumbs crumbs={crumbs} />
        ) : (
          // Keyed by route, so a page's trail hook is always the same one.
          <WithTrail key={last.id} crumbs={crumbs} useTrail={last.useTrail} />
        )}
      </ol>
    </nav>
  );
}

function WithTrail({ crumbs, useTrail }: { crumbs: Crumb[]; useTrail: () => TrailCrumb[] }) {
  const trail = useTrail();
  const page = crumbs.at(-1);
  return (
    <Crumbs
      crumbs={[
        ...crumbs,
        ...trail.map((t) => ({
          id: `${page?.id ?? ""}:${JSON.stringify(t.search)}`,
          label: t.label,
          to: page?.to,
          search: t.search,
        })),
      ]}
    />
  );
}

function Crumbs({ crumbs }: { crumbs: Crumb[] }) {
  return crumbs.map((crumb, i) => {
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
            // Crumbs link to many routes; their search is not typed per route.
            search={(crumb.search ?? {}) as LinkProps["search"]}
            className={classes.link}
            aria-current={last ? "page" : undefined}
            activeOptions={{ exact: true }}
          >
            {typeof crumb.label === "string" ? crumb.label : <crumb.label />}
          </Link>
        </li>
      </Fragment>
    );
  });
}
