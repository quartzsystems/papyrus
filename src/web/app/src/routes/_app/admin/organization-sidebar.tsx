// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute } from "@tanstack/react-router";
import { RequirePermission } from "../../../auth/guards";
import { SidebarLayoutPage } from "../../../admin/SidebarLayoutPage";

export const Route = createFileRoute("/_app/admin/organization-sidebar")({
  staticData: { crumb: "Organization Sidebar" },
  component: () => (
    <RequirePermission permission="settings.manage">
      <SidebarLayoutPage />
    </RequirePermission>
  ),
});
