// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute, Outlet } from "@tanstack/react-router";
import { RequirePermission } from "../../../../auth/guards";

// Admin / Users: the list, and the pages to add or edit a user under it.
export const Route = createFileRoute("/_app/admin/users")({
  staticData: { crumb: "Users" },
  component: () => (
    <RequirePermission permission="users.manage">
      <Outlet />
    </RequirePermission>
  ),
});
