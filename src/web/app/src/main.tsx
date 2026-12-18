// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import "@mantine/core/styles.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { installUnauthorizedHandler } from "./auth/unauthorized";
import { createAppRouter, createQueryClient } from "./router";

const root = document.getElementById("root");
if (root === null) {
  throw new Error("missing #root element");
}

const queryClient = createQueryClient();
const router = createAppRouter(queryClient);
installUnauthorizedHandler(queryClient, router);

createRoot(root).render(
  <StrictMode>
    <App queryClient={queryClient} router={router} />
  </StrictMode>,
);
