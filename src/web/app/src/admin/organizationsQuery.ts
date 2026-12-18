// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { queryOptions } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type Organization = Schemas["OrganizationView"];

/** Every organization the user can access (all pages), by name, for pickers. */
export const organizationsQueryOptions = queryOptions({
  queryKey: queryKeys.organizations,
  queryFn: async (): Promise<Organization[]> => {
    const all: Organization[] = [];
    let cursor: string | undefined;
    do {
      const { data, error, response } = await api.GET("/api/v1/organizations", {
        params: { query: { limit: 200, cursor } },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      all.push(...data.items);
      cursor = data.next_cursor ?? undefined;
    } while (cursor !== undefined);
    return all.sort((a, b) => a.name.localeCompare(b.name));
  },
});
