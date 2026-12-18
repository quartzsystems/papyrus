// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute } from "@tanstack/react-router";
import { LabelsPage } from "../../../admin/LabelsPage";

export const Route = createFileRoute("/_app/admin/organization-statuses")({
  staticData: { crumb: "Organization Statuses" },
  component: () => <LabelsPage kind="status" />,
});
