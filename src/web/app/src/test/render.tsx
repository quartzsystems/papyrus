// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createMemoryHistory } from "@tanstack/react-router";
import { render } from "@testing-library/react";
import { App } from "../App";
import type { User } from "../auth/session";
import { createAppRouter, createQueryClient } from "../router";
import { respond } from "./apiMock";

export const ADA: User = {
  id: "0192f0c4-0000-7000-8000-000000000001",
  short_id: 100000001,
  email: "ada@example.com",
  first_name: "Ada",
  last_name: "Lovelace",
  role: "admin",
  avatar_url: null,
  last_login_at: null,
  created_at: "2026-01-01T00:00:00Z",
};

export const GRACE: User = {
  id: "0192f0c4-0000-7000-8000-000000000002",
  short_id: 100000002,
  email: "grace@example.com",
  first_name: "Grace",
  last_name: "Hopper",
  role: "member",
  avatar_url: null,
  last_login_at: null,
  created_at: "2026-01-01T00:00:00Z",
};

export function sessionFor(user: User) {
  return { user, csrf_token: "csrf", expires_at: "2099-01-01T00:00:00Z" };
}

/** Makes GET /api/v1/me answer for `user`, or 401 for null. */
export function signIn(user: User | null): void {
  if (user === null) {
    respond("GET", "/api/v1/me", 401);
  } else {
    respond("GET", "/api/v1/me", 200, sessionFor(user));
  }
}

/** Renders the whole app at `path`, with the API mocked. */
export function renderApp(path: string) {
  const queryClient = createQueryClient();
  const router = createAppRouter(queryClient, createMemoryHistory({ initialEntries: [path] }));
  const utils = render(<App queryClient={queryClient} router={router} />);
  return { ...utils, router, queryClient };
}
