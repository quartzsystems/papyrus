// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute } from "@tanstack/react-router";
import { RequirePermission } from "../../../auth/guards";
import { PagePlaceholder } from "../../../components/PagePlaceholder";

export const Route = createFileRoute("/_app/admin/export")({
  staticData: { crumb: "Export Data" },
  component: () => (
    <RequirePermission permission="data.export">
      <PagePlaceholder title="Export Data" />
    </RequirePermission>
  ),
});
