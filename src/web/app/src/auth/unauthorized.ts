// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { QueryClient } from "@tanstack/react-query";
import { setEnrollmentRequiredHandler, setUnauthorizedHandler } from "../api/client";
import type { createAppRouter } from "../router";
import { clearSession, refetchSession, sessionQueryOptions } from "./session";

/** Requests whose 401 means a wrong password or code, not a lost session. */
const CREDENTIAL_ENDPOINTS = new Set([
  "/api/v1/auth/login",
  "/api/v1/auth/mfa/verify",
  "/api/v1/me/mfa/totp/enroll",
  "/api/v1/me/mfa/totp/disable",
  "/api/v1/me/mfa/recovery-codes",
  "/api/v1/me/password",
]);

/**
 * A 401 from any request while the user is in the app means the session is
 * gone: forget everything and go to the login page, which returns here.
 * A 401 for a wrong password or code, or while signed out, is left to the
 * caller.
 *
 * A 403 `mfa_enrollment_required` means the instance now requires two-factor
 * authentication and this user has none: the session is fetched again and the
 * login card walks them through setting it up, then returns here. A 403
 * `password_change_required` (an administrator just reset the password) goes
 * the same way, to choosing a new password.
 */
export function installUnauthorizedHandler(
  queryClient: QueryClient,
  router: ReturnType<typeof createAppRouter>,
): () => void {
  setEnrollmentRequiredHandler(() => {
    if (router.state.location.pathname === "/login") return;
    const here = router.state.location.href;
    void refetchSession(queryClient).then(() =>
      router.navigate({ to: "/login", search: { redirect: here }, replace: true }),
    );
  });
  setUnauthorizedHandler((request) => {
    const path = new URL(request.url, window.location.origin).pathname;
    if (CREDENTIAL_ENDPOINTS.has(path)) return;
    if (!queryClient.getQueryData(sessionQueryOptions.queryKey)) return;
    const here = router.state.location.href;
    clearSession(queryClient);
    void router.navigate({ to: "/login", search: { redirect: here }, replace: true });
  });
  return () => {
    setUnauthorizedHandler(null);
    setEnrollmentRequiredHandler(null);
  };
}
