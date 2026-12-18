// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Title } from "@mantine/core";
import { createFileRoute } from "@tanstack/react-router";
import { RequirePermission } from "../../auth/guards";

export const Route = createFileRoute("/_app/admin")({
  component: AdminRoute,
});

function AdminRoute() {
  return (
    <RequirePermission permission="admin.access">
      <Title order={1}>Admin</Title>
    </RequirePermission>
  );
}
