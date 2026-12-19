// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { QueryClient } from "@tanstack/react-query";
import { createRouter, type RouterHistory } from "@tanstack/react-router";
import type { ComponentType } from "react";
import type { TrailCrumb } from "./layout/Breadcrumbs";
import type { SidebarName } from "./layout/sidebars";
import { routeTree } from "./routeTree.gen";

/** What every route can reach through `context`. */
export interface RouterContext {
  queryClient: QueryClient;
}

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: false, staleTime: 30_000 },
      mutations: { retry: false },
    },
  });
}

export function createAppRouter(queryClient: QueryClient, history?: RouterHistory) {
  return createRouter({
    routeTree,
    context: { queryClient },
    defaultPreload: "intent",
    scrollRestoration: true,
    ...(history === undefined ? {} : { history }),
  });
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
  interface StaticDataRouteOption {
    /** The sidebar this route and those below it show (see layout/sidebars). */
    sidebar?: SidebarName;
    /**
     * This route's label in the breadcrumb bar: text, or a component for one
     * that depends on data, such as the organization's name.
     */
    crumb?: string | ComponentType;
    /**
     * A hook naming crumbs this page adds after its own while it is the
     * current page, such as the folder it shows.
     */
    useCrumbTrail?: () => TrailCrumb[];
    /**
     * A hook naming crumbs that go before this route's own, on the page of the
     * crumb before them: such as the folders a document is in.
     */
    useCrumbParents?: () => TrailCrumb[];
    /**
     * Below an organization: `false` leaves out the organization's name and
     * logo above the page, for pages with their own heading, such as Passwords.
     */
    organizationHeader?: false;
    /**
     * The page fills the whole area under the breadcrumb bar, without the
     * usual margins, and does not scroll: such as a canvas.
     */
    fullBleed?: true;
  }
}
