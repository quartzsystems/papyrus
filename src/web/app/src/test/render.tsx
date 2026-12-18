// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createMemoryHistory } from "@tanstack/react-router";
import { render } from "@testing-library/react";
import { App } from "../App";
import type { ServerPermission } from "../auth/permissions";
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
  custom_role_id: null,
  all_organizations: true,
  organization_ids: [],
  group_ids: [],
  avatar_url: null,
  last_login_at: null,
  created_at: "2026-01-01T00:00:00Z",
  mfa_enabled: false,
  mfa_required: false,
};

export const GRACE: User = {
  id: "0192f0c4-0000-7000-8000-000000000002",
  short_id: 100000002,
  email: "grace@example.com",
  first_name: "Grace",
  last_name: "Hopper",
  role: "read_only",
  custom_role_id: null,
  all_organizations: true,
  organization_ids: [],
  group_ids: [],
  avatar_url: null,
  last_login_at: null,
  created_at: "2026-01-01T00:00:00Z",
  mfa_enabled: false,
  mfa_required: false,
};

/** What each built-in role allows, as the server sends it. */
export const ROLE_PERMISSIONS: Record<Exclude<User["role"], "custom">, ServerPermission[]> = {
  admin: [
    "documentation.create",
    "documentation.edit",
    "documentation.delete",
    "documentation.permissions",
    "organizations.create",
    "organizations.edit",
    "organizations.archive",
    "users.manage",
    "groups.manage",
    "activity_logs.view",
    "data.import",
    "data.export",
    "roles.manage",
    "settings.manage",
    "administrators.manage",
  ],
  manager: [
    "documentation.create",
    "documentation.edit",
    "documentation.delete",
    "documentation.permissions",
    "organizations.create",
    "organizations.edit",
    "organizations.archive",
    "users.manage",
    "groups.manage",
    "activity_logs.view",
    "data.import",
  ],
  editor: [
    "documentation.create",
    "documentation.edit",
    "documentation.delete",
    "documentation.permissions",
    "organizations.create",
    "organizations.edit",
    "organizations.archive",
  ],
  creator: [
    "documentation.create",
    "documentation.edit",
    "documentation.permissions",
    "organizations.create",
    "organizations.edit",
  ],
  read_only: [],
};

export function sessionFor(user: User, permissions?: ServerPermission[]) {
  return {
    user,
    permissions:
      permissions ?? (user.role === "custom" ? [] : ROLE_PERMISSIONS[user.role]),
    all_organizations: user.role === "admin" || user.all_organizations,
    csrf_token: "csrf",
    expires_at: "2099-01-01T00:00:00Z",
    mfa_enrollment_required: false,
    password_change_required: false,
    version: "0.0.0",
    build_id: "test",
  };
}

/** Makes GET /api/v1/me answer for `user` (with its role's permissions, or the given ones), or 401 for null. */
export function signIn(user: User | null, permissions?: ServerPermission[]): void {
  if (user === null) {
    respond("GET", "/api/v1/me", 401);
  } else {
    respond("GET", "/api/v1/me", 200, sessionFor(user, permissions));
  }
}

/** Renders the whole app at `path`, with the API mocked. */
export function renderApp(path: string) {
  const queryClient = createQueryClient();
  const router = createAppRouter(queryClient, createMemoryHistory({ initialEntries: [path] }));
  const utils = render(<App queryClient={queryClient} router={router} />);
  return { ...utils, router, queryClient };
}

/** An organization as GET /api/v1/organizations lists it. */
export function organization(id: string, name: string, extra: Record<string, unknown> = {}) {
  return {
    id,
    short_id: 100000000 + Number.parseInt(id.slice(-4), 16),
    name,
    short_name: null,
    type: null,
    status: null,
    description: "",
    logo_url: null,
    favorite: false,
    created_at: "2026-01-01T00:00:00Z",
    updated_at: "2026-01-01T00:00:00Z",
    archived_at: null,
    ...extra,
  };
}

/** A page of the organizations list holding `items`. */
export function organizationPage(items: unknown[]) {
  return { items, matching: items.length, total: items.length };
}
