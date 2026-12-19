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
  search: Record<string, string | number>;
}

interface Crumb {
  id: string;
  label: string | ComponentType;
  to: LinkProps["to"];
  search?: Record<string, string | number>;
}

/**
 * The bar under the header: the current page's place, one crumb for each route
 * on the way that names one (`staticData.crumb`), with any the current page
 * adds before its own (`staticData.useCrumbParents`) or after it
 * (`staticData.useCrumbTrail`). Every crumb is a link; the last is the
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
                useParents: match.staticData.useCrumbParents,
              },
            ],
      ),
  });
  const crumbs: Crumb[] = matches.map(({ id, label, to }) => ({ id, label, to }));
  const last = matches.at(-1);
  // Any crumb on the way may name its parents: a password's, on its edit page too.
  const withParents = [...matches].reverse().find((m) => m.useParents !== undefined);
  return (
    <nav aria-label="Breadcrumb" className={classes.bar}>
      <ol className={classes.list}>
        {withParents?.useParents !== undefined ? (
          // Keyed by route, so a page's hook is always the same one.
          <WithParents
            key={withParents.id}
            crumbs={crumbs}
            of={withParents.id}
            useParents={withParents.useParents}
          />
        ) : last?.useTrail !== undefined ? (
          <WithTrail key={last.id} crumbs={crumbs} useTrail={last.useTrail} />
        ) : (
          <Crumbs crumbs={crumbs} />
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

function WithParents({
  crumbs,
  of,
  useParents,
}: {
  crumbs: Crumb[];
  /** The crumb they go before. */
  of: string;
  useParents: () => TrailCrumb[];
}) {
  const parents = useParents();
  const at = crumbs.findIndex((c) => c.id === of);
  // They link to the page of the crumb before them, such as Documents.
  const above = at > 0 ? crumbs[at - 1] : undefined;
  if (above === undefined) return <Crumbs crumbs={crumbs} />;
  return (
    <Crumbs
      crumbs={[
        ...crumbs.slice(0, at),
        ...parents.map((t) => ({
          id: `${above.id}:${JSON.stringify(t.search)}`,
          label: t.label,
          to: above.to,
          search: t.search,
        })),
        ...crumbs.slice(at),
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
