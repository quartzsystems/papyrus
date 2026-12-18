// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Outlet, createFileRoute } from "@tanstack/react-router";
import { RequirePermission } from "../../auth/guards";

// The Admin section: its pages are below /admin, with the admin sidebar. The
// permission check covers them all.
export const Route = createFileRoute("/_app/admin")({
  staticData: { sidebar: "admin", crumb: "Admin" },
  component: () => (
    <RequirePermission permission="admin.access">
      <Outlet />
    </RequirePermission>
  ),
});
