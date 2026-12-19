// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Anchor, Button, Center, Loader, Stack, Text, TextInput, Title } from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle, IconMailCheck } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { useState } from "react";
import { requireSignedOut } from "../auth/guards";
import { useRequestPasswordReset } from "../auth/passwordReset";
import { brandingQueryOptions } from "../branding/queries";
import { SignedOutCard } from "../components/SignedOutCard";
import { usePageTitle } from "../components/usePageTitle";

export const Route = createFileRoute("/forgot-password")({
  beforeLoad: requireSignedOut,
  component: ForgotPasswordPage,
});

// Deliberately loose: the server decides whether the account exists.
const EMAIL = /^[^\s@]+@[^\s@]+$/;

/**
 * A link to reset the password, by email, when the instance can send one;
 * otherwise whom to ask.
 */
function ForgotPasswordPage() {
  usePageTitle("Forgot password");
  const branding = useQuery(brandingQueryOptions);
  const [sentTo, setSentTo] = useState<string | null>(null);
  let body;
  if (branding.isPending) {
    body = (
      <Center py="md">
        <Loader size="sm" aria-label="Loading" />
      </Center>
    );
  } else if (sentTo !== null) {
    body = (
      <Stack gap="sm">
        <Alert color="teal" variant="light" icon={<IconMailCheck aria-hidden />}>
          If an account uses {sentTo}, we have sent it a link to choose a new password.
        </Alert>
        <Text size="sm" c="dimmed">
          The link works for 60 minutes. No email? Check your spam folder, or ask again.
        </Text>
      </Stack>
    );
  } else if (branding.data?.password_reset === true) {
    body = <RequestForm onSent={setSentTo} />;
  } else {
    body = (
      <Text size="sm">
        Ask your Papyrus administrator to reset your password; this site cannot send email.
      </Text>
    );
  }
  return (
    <SignedOutCard>
      <Stack gap="md">
        <Title order={1} size="h3">
          Forgot your password?
        </Title>
        {body}
        <Anchor component={Link} to="/login" size="sm">
          Back to sign in
        </Anchor>
      </Stack>
    </SignedOutCard>
  );
}

function RequestForm({ onSent }: { onSent: (email: string) => void }) {
  const request = useRequestPasswordReset();
  const form = useForm({
    mode: "controlled",
    initialValues: { email: "" },
    validate: {
      email: (value) => {
        if (value.trim() === "") return "Enter your email address.";
        return EMAIL.test(value.trim()) ? null : "Enter a valid email address.";
      },
    },
  });
  return (
    <form
      noValidate
      onSubmit={form.onSubmit(({ email }) => {
        request.mutate(email.trim(), {
          onSuccess: () => {
            onSent(email.trim());
          },
        });
      })}
    >
      <Stack gap="md">
        <Text size="sm">Enter your email address and we will send you a link to choose a new password.</Text>
        {request.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {request.error.message}
          </Alert>
        )}
        <TextInput
          label="Email"
          type="email"
          autoComplete="username"
          autoFocus
          key={form.key("email")}
          {...form.getInputProps("email")}
        />
        <Button type="submit" fullWidth loading={request.isPending}>
          Send Reset Link
        </Button>
      </Stack>
    </form>
  );
}
