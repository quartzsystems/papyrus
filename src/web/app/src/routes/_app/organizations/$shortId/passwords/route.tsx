// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute, Outlet } from "@tanstack/react-router";

// An organization's passwords: their own headings, without the organization's.
export const Route = createFileRoute("/_app/organizations/$shortId/passwords")({
  staticData: { crumb: "Passwords", organizationHeader: false },
  component: Outlet,
});
