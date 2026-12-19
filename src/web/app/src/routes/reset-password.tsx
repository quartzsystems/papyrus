// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Anchor, Button, Center, Loader, PasswordInput, Stack, Text, Title } from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle, IconCircleCheck } from "@tabler/icons-react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, createFileRoute } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { ApiProblem } from "../api/problem";
import { checkPasswordReset, useCompletePasswordReset } from "../auth/passwordReset";
import { refetchSession } from "../auth/session";
import { SignedOutCard } from "../components/SignedOutCard";
import { usePageTitle } from "../components/usePageTitle";

// Open to anyone with a link: whoever is signed in here, the link is for
// the account it was sent to.
export const Route = createFileRoute("/reset-password")({
  component: ResetPasswordPage,
});

/**
 * The link's token, from after the # where the email put it, so it never
 * reaches a server log.
 */
function readToken(): string {
  return window.location.hash.replace(/^#/, "");
}

/** Where a link from a password reset email leads: choosing a new password. */
function ResetPasswordPage() {
  usePageTitle("Reset password");
  const [token] = useState(readToken);
  // Out of the address bar and history once read.
  useEffect(() => {
    if (window.location.hash !== "") {
      window.history.replaceState(window.history.state, "", window.location.pathname);
    }
  }, []);
  const check = useQuery({
    queryKey: ["password-reset", token],
    queryFn: () => checkPasswordReset(token),
    enabled: token !== "",
    retry: false,
    staleTime: Infinity,
  });
  const [done, setDone] = useState(false);

  let body;
  if (done) {
    body = (
      <Stack gap="md">
        <Alert color="teal" variant="light" icon={<IconCircleCheck aria-hidden />}>
          Your password is set. You are signed out everywhere; sign in with the new password.
        </Alert>
        <Button component={Link} to="/login" fullWidth>
          Sign In
        </Button>
      </Stack>
    );
  } else if (token === "" || check.data === false) {
    body = <Expired />;
  } else if (check.isPending) {
    body = (
      <Center py="md">
        <Loader size="sm" aria-label="Loading" />
      </Center>
    );
  } else if (check.isError) {
    body = (
      <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
        {check.error.message}
      </Alert>
    );
  } else {
    body = (
      <NewPasswordForm
        token={token}
        onDone={() => {
          setDone(true);
        }}
        onExpired={() => {
          void check.refetch();
        }}
      />
    );
  }
  return (
    <SignedOutCard>
      <Stack gap="md">
        <Title order={1} size="h3">
          Choose a new password
        </Title>
        {body}
      </Stack>
    </SignedOutCard>
  );
}

function Expired() {
  return (
    <Stack gap="md">
      <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />}>
        This link has expired or has already been used.
      </Alert>
      <Button component={Link} to="/forgot-password" variant="default" fullWidth>
        Ask for a New Link
      </Button>
      <Anchor component={Link} to="/login" size="sm">
        Back to sign in
      </Anchor>
    </Stack>
  );
}

function NewPasswordForm({
  token,
  onDone,
  onExpired,
}: {
  token: string;
  onDone: () => void;
  onExpired: () => void;
}) {
  const complete = useCompletePasswordReset();
  const queryClient = useQueryClient();
  const form = useForm({
    mode: "controlled",
    initialValues: { password: "", confirm: "" },
    validate: {
      password: (v) => (v === "" ? "Enter a new password." : null),
      confirm: (v, values) => (v === values.password ? null : "The passwords do not match."),
    },
  });
  return (
    <form
      noValidate
      onSubmit={form.onSubmit(({ password }) => {
        complete.mutate(
          { token, password },
          {
            onSuccess: () => {
              // Whoever was signed in on this browser may have been signed out.
              void refetchSession(queryClient);
              onDone();
            },
            onError: (e) => {
              if (e instanceof ApiProblem && e.status === 410) onExpired();
            },
          },
        );
      })}
    >
      <Stack gap="md">
        <Text size="sm">Your new password replaces the old one, which stops working.</Text>
        {complete.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {complete.error.message}
          </Alert>
        )}
        <PasswordInput
          label="New Password"
          autoComplete="new-password"
          autoFocus
          key={form.key("password")}
          {...form.getInputProps("password")}
        />
        <PasswordInput
          label="Confirm New Password"
          autoComplete="new-password"
          key={form.key("confirm")}
          {...form.getInputProps("confirm")}
        />
        <Button type="submit" fullWidth loading={complete.isPending}>
          Set Password
        </Button>
      </Stack>
    </form>
  );
}
