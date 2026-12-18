// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The session: GET /api/v1/me, cached under queryKeys.session. `null` means
// signed out (the server answered 401).

import { queryOptions, type QueryClient } from "@tanstack/react-query";
import { api, setCsrfToken, type Schemas } from "../api/client";
import { queryKeys } from "../api/queryKeys";

export type SessionInfo = Schemas["SessionInfo"];
export type User = Schemas["UserView"];

export const sessionQueryOptions = queryOptions({
  queryKey: queryKeys.session,
  queryFn: async (): Promise<SessionInfo | null> => {
    const { data, response } = await api.GET("/api/v1/me");
    if (response.status === 401) {
      setCsrfToken(null);
      return null;
    }
    if (data === undefined) {
      throw new Error(`GET /api/v1/me failed: HTTP ${String(response.status)}`);
    }
    setCsrfToken(data.csrf_token);
    return data;
  },
  staleTime: 5 * 60_000,
});

/** The cached session, fetching it first if there is none. */
export function ensureSession(queryClient: QueryClient): Promise<SessionInfo | null> {
  return queryClient.query({ ...sessionQueryOptions, staleTime: "static" });
}

/** Asks the server again, whatever is cached (after signing in). */
export function refetchSession(queryClient: QueryClient): Promise<SessionInfo | null> {
  return queryClient.query({ ...sessionQueryOptions, staleTime: 0 });
}

/** Forgets everything about the signed-in user on this side. */
export function clearSession(queryClient: QueryClient): void {
  setCsrfToken(null);
  queryClient.clear();
  queryClient.setQueryData(sessionQueryOptions.queryKey, null);
}
