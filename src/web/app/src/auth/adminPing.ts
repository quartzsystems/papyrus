// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { queryOptions } from "@tanstack/react-query";
import { api } from "../api/client";
import { queryKeys } from "../api/queryKeys";

/**
 * GET /api/v1/admin/ping: whether the server lets this user use
 * administration. `true` on 204, `false` on 403.
 */
export const adminPingQueryOptions = queryOptions({
  queryKey: queryKeys.adminPing,
  queryFn: async (): Promise<boolean> => {
    const { response } = await api.GET("/api/v1/admin/ping");
    if (response.status === 204) return true;
    if (response.status === 403) return false;
    throw new Error(`GET /api/v1/admin/ping failed: HTTP ${String(response.status)}`);
  },
});
