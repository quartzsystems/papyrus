// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Any path no other route matches: "Page not found" inside the frame.

import { createFileRoute } from "@tanstack/react-router";
import { NotFoundPage } from "../../components/NotFoundPage";

export const Route = createFileRoute("/_app/$")({
  component: NotFoundPage,
});
