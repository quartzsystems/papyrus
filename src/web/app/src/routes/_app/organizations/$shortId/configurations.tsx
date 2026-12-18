// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute } from "@tanstack/react-router";
import { OrganizationPlaceholder } from "../../../../organizations/OrganizationPage";

export const Route = createFileRoute("/_app/organizations/$shortId/configurations")({
  staticData: { crumb: "Configurations" },
  component: () => <OrganizationPlaceholder title="Configurations" />,
});
