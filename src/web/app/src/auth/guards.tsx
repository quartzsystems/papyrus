// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Route guards. The server enforces every rule; these decide what to show.

import type { QueryClient } from "@tanstack/react-query";
import { getRouteApi, redirect, type ParsedLocation } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { NotAuthorizedPage } from "../components/NotAuthorizedPage";
import { can, type Permission } from "./permissions";
import { HOME_PATH } from "./redirect";
import { ensureSession, type User } from "./session";

interface GuardArgs {
  context: { queryClient: QueryClient };
  location: ParsedLocation;
}

/**
 * For every page inside the app frame: signed-out users go to the login page,
 * which brings them back here afterwards. `remember` false drops the way back
 * (used for paths that do not exist).
 */
export async function requireUser(
  { context, location }: GuardArgs,
  remember = true,
): Promise<{ user: User }> {
  const session = await ensureSession(context.queryClient);
  if (session === null) {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- the router's control flow
    throw redirect({
      to: "/login",
      search: remember ? { redirect: location.href } : {},
      replace: true,
    });
  }
  return { user: session.user };
}

/** For pages only signed-out users see (the login page). */
export async function requireSignedOut({ context }: GuardArgs): Promise<void> {
  const session = await ensureSession(context.queryClient);
  if (session !== null) {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- the router's control flow
    throw redirect({ to: HOME_PATH, replace: true });
  }
}

const appRoute = getRouteApi("/_app");

/** The signed-in user, inside the app frame. */
export function useCurrentUser(): User {
  return appRoute.useRouteContext().user;
}

/** Shows `children` only to users with `permission`, else the not-authorized page. */
export function RequirePermission({
  permission,
  children,
}: {
  permission: Permission;
  children: ReactNode;
}) {
  const user = useCurrentUser();
  return can(user, permission) ? children : <NotAuthorizedPage />;
}
