// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useQueryClient } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { refetchSession } from "./session";

/**
 * After a change to the signed-in user (their name, picture, role, groups):
 * the session again, then the routes' context, which the header and pages
 * read the user from, so they show it at once.
 */
export function useRefreshSession(): () => Promise<void> {
  const queryClient = useQueryClient();
  const router = useRouter();
  return async () => {
    await refetchSession(queryClient);
    await router.invalidate();
  };
}
