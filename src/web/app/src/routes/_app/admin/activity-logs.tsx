// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute } from "@tanstack/react-router";
import { RequirePermission } from "../../../auth/guards";
import { PagePlaceholder } from "../../../components/PagePlaceholder";

export const Route = createFileRoute("/_app/admin/activity-logs")({
  staticData: { crumb: "Activity Logs" },
  component: () => (
    <RequirePermission permission="activity_logs.view">
      <PagePlaceholder title="Activity Logs" />
    </RequirePermission>
  ),
});
