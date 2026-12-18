// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Anchor,
  Button,
  Center,
  Group,
  Input,
  PasswordInput,
  Stack,
  TextInput,
  Title,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { requireSignedOut } from "../auth/guards";
import { loginMessage, useLogin } from "../auth/login";
import { safeRedirect } from "../auth/redirect";
import { Logo } from "../components/Logo";
import { SignedOutCard } from "../components/SignedOutCard";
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

const PASSWORD_ID = "login-password";

// Deliberately loose: the server decides whether the account exists.
const EMAIL = /^[^\s@]+@[^\s@]+$/;

function LoginPage() {
  usePageTitle("Sign in");
  const search = Route.useSearch();
  const navigate = useNavigate();
  const login = useLogin();
  const passwordRef = useRef<HTMLInputElement>(null);
  const [failures, setFailures] = useState(0);

  const form = useForm({
    mode: "controlled",
    initialValues: { email: "", password: "" },
    validate: {
      email: (value) => {
        if (value.trim() === "") return "Enter your email address.";
        return EMAIL.test(value.trim()) ? null : "Enter a valid email address.";
      },
      password: (value) => (value === "" ? "Enter your password." : null),
    },
  });

  // After a failure the fields are enabled again; then the password gets focus.
  useEffect(() => {
    if (failures > 0) passwordRef.current?.focus();
  }, [failures]);

  const submit = form.onSubmit((values) => {
    login.mutate(
      { email: values.email.trim(), password: values.password },
      {
        onSuccess: () => {
          void navigate({ href: safeRedirect(search.redirect), replace: true });
        },
        onError: () => {
          form.setFieldValue("password", "");
          setFailures((n) => n + 1);
        },
      },
    );
  });

  const busy = login.isPending;

  return (
    <SignedOutCard>
        <form onSubmit={submit} noValidate>
          <Stack gap="md">
            <Title order={1}>
              <Center>
                <Logo h="3rem" />
              </Center>
            </Title>
            {login.isError && (
              <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
                {loginMessage(login.error)}
              </Alert>
            )}
            <TextInput
              label="Email"
             
              type="email"
              autoComplete="username"
              // The page exists only to sign in.
              autoFocus
              disabled={busy}
              key={form.key("email")}
              {...form.getInputProps("email")}
            />
            {/* The label stands apart from the input so the link beside it is
                not inside a <label>. */}
            <div>
              <Group justify="space-between" wrap="nowrap">
                <Input.Label htmlFor={PASSWORD_ID}>Password</Input.Label>
                <Anchor component={Link} to="/forgot-password" size="xs">
                  Forgot password?
                </Anchor>
              </Group>
              <PasswordInput
                id={PASSWORD_ID}
               
                autoComplete="current-password"
                disabled={busy}
                ref={passwordRef}
                key={form.key("password")}
                {...form.getInputProps("password")}
              />
            </div>
            <Button type="submit" fullWidth loading={busy}>
              Sign in
            </Button>
          </Stack>
        </form>
    </SignedOutCard>
  );
}
