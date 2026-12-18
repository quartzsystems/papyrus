// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Route guards. The server enforces every rule; these decide what to show.

import type { QueryClient } from "@tanstack/react-query";
import { getRouteApi, redirect, type ParsedLocation } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { NotAuthorizedPage } from "../components/NotAuthorizedPage";
import { can, type Permission, type ServerPermission } from "./permissions";
import { HOME_PATH } from "./redirect";
import { ensureSession, type User } from "./session";

/** What every page inside the app frame gets from its route context. */
export interface AppContext {
  user: User;
  permissions: readonly ServerPermission[];
  /** Works in every organization (directly or as an administrator). */
  allOrganizations: boolean;
}

interface GuardArgs {
  context: { queryClient: QueryClient };
  location: ParsedLocation;
}

/**
 * For every page inside the app frame: signed-out users go to the login page,
 * which brings them back here afterwards. So do users who must choose a new
 * password or set up two-factor authentication first: the login card does
 * that. `remember` false
 * drops the way back (used for paths that do not exist).
 */
export async function requireUser(
  { context, location }: GuardArgs,
  remember = true,
): Promise<AppContext> {
  const session = await ensureSession(context.queryClient);
  if (session === null || session.password_change_required || session.mfa_enrollment_required) {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- the router's control flow
    throw redirect({
      to: "/login",
      search: remember ? { redirect: location.href } : {},
      replace: true,
    });
  }
  return {
    user: session.user,
    permissions: session.permissions,
    allOrganizations: session.all_organizations,
  };
}

/**
 * For pages only signed-out users see (the login page), and users who must
 * still choose a password or set up two-factor authentication.
 */
export async function requireSignedOut({ context }: GuardArgs): Promise<void> {
  const session = await ensureSession(context.queryClient);
  if (session !== null && !session.password_change_required && !session.mfa_enrollment_required) {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- the router's control flow
    throw redirect({ to: HOME_PATH, replace: true });
  }
}

const appRoute = getRouteApi("/_app");

/** The signed-in user, inside the app frame. */
export function useCurrentUser(): User {
  return appRoute.useRouteContext().user;
}

/** The signed-in user's permissions, inside the app frame. */
export function usePermissions(): readonly ServerPermission[] {
  return appRoute.useRouteContext().permissions;
}

/** Whether the signed-in user works in every organization. */
export function useAllOrganizations(): boolean {
  return appRoute.useRouteContext().allOrganizations;
}

/** Whether the signed-in user has `permission`. */
export function useCan(permission: Permission): boolean {
  return can(usePermissions(), permission);
}

/** Shows `children` only to users with `permission`, else the not-authorized page. */
export function RequirePermission({
  permission,
  children,
}: {
  permission: Permission;
  children: ReactNode;
}) {
  return useCan(permission) ? children : <NotAuthorizedPage />;
}
