// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Center, Title } from "@mantine/core";
import { createFileRoute } from "@tanstack/react-router";
import { requireSignedOut } from "../auth/guards";
import { usePageTitle } from "../components/usePageTitle";

interface LoginSearch {
  /** Where to go after signing in; checked by safeRedirect before use. */
  redirect?: string;
}

export const Route = createFileRoute("/login")({
  validateSearch: (search: Record<string, unknown>): LoginSearch =>
    typeof search.redirect === "string" ? { redirect: search.redirect } : {},
  beforeLoad: requireSignedOut,
  component: LoginPage,
});

function LoginPage() {
  usePageTitle("Sign in");
  return (
    <Center h="100dvh">
      <Title order={1}>Papyrus</Title>
    </Center>
  );
}
