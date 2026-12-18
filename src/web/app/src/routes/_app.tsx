// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Every signed-in page sits under this pathless layout route, inside the frame.

import { Outlet, createFileRoute } from "@tanstack/react-router";
import { requireUser } from "../auth/guards";
import type { User } from "../auth/session";
import { AppFrame } from "../layout/AppFrame";

export const Route = createFileRoute("/_app")({
  beforeLoad: (args): Promise<{ user: User }> => {
    // Unknown paths send signed-out users to the login page without a way back.
    const matches: readonly { routeId: string }[] = args.matches;
    const leaf = matches[matches.length - 1];
    return requireUser(args, leaf?.routeId !== "/_app/$");
  },
  component: AppLayout,
});

function AppLayout() {
  return (
    <AppFrame>
      <Outlet />
    </AppFrame>
  );
}
