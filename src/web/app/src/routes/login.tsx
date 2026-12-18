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
import { useQueryClient } from "@tanstack/react-query";
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { requireSignedOut } from "../auth/guards";
import { loginMessage, useLogin } from "../auth/login";
import { useSignOut } from "../auth/logout";
import { safeRedirect } from "../auth/redirect";
import { refetchSession, sessionQueryOptions } from "../auth/session";
import { Logo } from "../components/Logo";
import { SignedOutCard } from "../components/SignedOutCard";
import { usePageTitle } from "../components/usePageTitle";
import { CodeStep } from "../login/CodeStep";
import { EnrollStep } from "../login/EnrollStep";
import { RecoveryCodesStep } from "../login/RecoveryCodesStep";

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

/** Where the sign-in card is. */
type Step =
  | { kind: "password"; notice?: string }
  /** The password was right; a code from the app comes next. */
  | { kind: "code"; email: string }
  /** Signed in, but the instance requires an authenticator first. */
  | { kind: "enroll"; password: string | null }
  | { kind: "recovery_codes"; codes: string[] };

function LoginPage() {
  usePageTitle("Sign in");
  const search = Route.useSearch();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const signOut = useSignOut();
  const [continuing, setContinuing] = useState(false);
  // A session that must still set up two-factor authentication starts there.
  const [step, setStep] = useState<Step>(() =>
    queryClient.getQueryData(sessionQueryOptions.queryKey)?.mfa_enrollment_required === true
      ? { kind: "enroll", password: null }
      : { kind: "password" },
  );

  const enter = () => {
    void navigate({ href: safeRedirect(search.redirect), replace: true });
  };

  let body;
  switch (step.kind) {
    case "password":
      body = (
        <PasswordStep
          notice={step.notice}
          onSignedIn={(enrollmentRequired, password) => {
            if (enrollmentRequired) setStep({ kind: "enroll", password });
            else enter();
          }}
          onMfaRequired={(email) => {
            setStep({ kind: "code", email });
          }}
        />
      );
      break;
    case "code":
      body = (
        <CodeStep
          email={step.email}
          onSignedIn={enter}
          onRestart={(notice) => {
            setStep({ kind: "password", notice });
          }}
        />
      );
      break;
    case "enroll":
      body = (
        <EnrollStep
          password={step.password}
          onEnabled={(codes) => {
            setStep({ kind: "recovery_codes", codes });
          }}
          onSignOut={() => {
            signOut.mutate(undefined, {
              onSettled: () => {
                setStep({ kind: "password" });
              },
            });
          }}
        />
      );
      break;
    case "recovery_codes":
      body = (
        <RecoveryCodesStep
          codes={step.codes}
          busy={continuing}
          onContinue={() => {
            setContinuing(true);
            // The session no longer needs enrollment; the app frame checks.
            void refetchSession(queryClient).then(enter);
          }}
        />
      );
      break;
  }

  return (
    <SignedOutCard wide={step.kind === "enroll" || step.kind === "recovery_codes"}>
      <Stack gap="md">
        <Title order={1}>
          <Center>
            <Logo h="3rem" />
          </Center>
        </Title>
        {body}
      </Stack>
    </SignedOutCard>
  );
}

const PASSWORD_ID = "login-password";

// Deliberately loose: the server decides whether the account exists.
const EMAIL = /^[^\s@]+@[^\s@]+$/;

interface PasswordStepProps {
  /** Why the user is back here, such as a sign-in that timed out. */
  notice?: string;
  /** Signed in; `password` is kept only to set up an authenticator next. */
  onSignedIn: (enrollmentRequired: boolean, password: string) => void;
  onMfaRequired: (email: string) => void;
}

function PasswordStep({ notice, onSignedIn, onMfaRequired }: PasswordStepProps) {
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
    const email = values.email.trim();
    login.mutate(
      { email, password: values.password },
      {
        onSuccess: (result) => {
          if (result.kind === "mfa_required") onMfaRequired(email);
          else onSignedIn(result.session.mfa_enrollment_required, values.password);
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
    <form onSubmit={submit} noValidate>
      <Stack gap="md">
        {login.isError ? (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {loginMessage(login.error)}
          </Alert>
        ) : (
          notice !== undefined && (
            <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {notice}
            </Alert>
          )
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
  );
}
