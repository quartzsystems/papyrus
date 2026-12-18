// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Anchor, Stack, Text, Title } from "@mantine/core";
import { Link, createFileRoute } from "@tanstack/react-router";
import { requireSignedOut } from "../auth/guards";
import { SignedOutCard } from "../components/SignedOutCard";
import { usePageTitle } from "../components/usePageTitle";

export const Route = createFileRoute("/forgot-password")({
  beforeLoad: requireSignedOut,
  component: ForgotPasswordPage,
});

// Papyrus cannot send email or reset passwords yet; until it can, this page
// says whom to ask.
function ForgotPasswordPage() {
  usePageTitle("Forgot password");
  return (
    <SignedOutCard>
      <Stack gap="md">
        <Title order={1} size="h3">
          Forgot your password?
        </Title>
        <Text size="sm">
          Papyrus cannot reset passwords by email yet. Ask your Papyrus administrator for
          help signing in.
        </Text>
        <Anchor component={Link} to="/login" size="sm">
          Back to sign in
        </Anchor>
      </Stack>
    </SignedOutCard>
  );
}
