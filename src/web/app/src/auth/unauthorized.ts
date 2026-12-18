// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { QueryClient } from "@tanstack/react-query";
import { setUnauthorizedHandler } from "../api/client";
import type { createAppRouter } from "../router";
import { clearSession, sessionQueryOptions } from "./session";

const LOGIN_ENDPOINT = "/api/v1/auth/login";

/**
 * A 401 from any request while the user is in the app means the session is
 * gone: forget everything and go to the login page, which returns here.
 * A 401 from the login request itself (wrong password) or while signed out
 * is left to the caller.
 */
export function installUnauthorizedHandler(
  queryClient: QueryClient,
  router: ReturnType<typeof createAppRouter>,
): () => void {
  setUnauthorizedHandler((request) => {
    const path = new URL(request.url, window.location.origin).pathname;
    if (path === LOGIN_ENDPOINT) return;
    if (!queryClient.getQueryData(sessionQueryOptions.queryKey)) return;
    const here = router.state.location.href;
    clearSession(queryClient);
    void router.navigate({ to: "/login", search: { redirect: here }, replace: true });
  });
  return () => {
    setUnauthorizedHandler(null);
  };
}
