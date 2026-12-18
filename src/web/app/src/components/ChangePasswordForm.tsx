// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, PasswordInput, Stack, TextInput } from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { changePasswordProblem, useChangePassword } from "../auth/password";
import {
  describePolicy,
  passwordPolicyQueryOptions,
  passwordProblem,
} from "../auth/passwordPolicy";

interface Props {
  /** The current password if it was just typed (signing in); else asked for. */
  currentPassword: string | null;
  /** The user has two-factor authentication: a code is needed too. */
  mfa: boolean;
  submitLabel: string;
  /** Changed; `password` is the new one. */
  onChanged: (password: string) => void;
  onCancel?: () => void;
}

/**
 * Choosing a new sign-in password: the current one (unless just typed), the
 * new one twice, and a code when two-factor authentication is on. The
 * instance's policy is shown under the new password and checked here first.
 */
export function ChangePasswordForm({
  currentPassword,
  mfa,
  submitLabel,
  onChanged,
  onCancel,
}: Props) {
  const policy = useQuery(passwordPolicyQueryOptions);
  const change = useChangePassword();
  const form = useForm({
    mode: "controlled",
    initialValues: { current: currentPassword ?? "", next: "", repeat: "", code: "" },
    validate: {
      current: (v) => (v === "" ? "Enter your current password." : null),
      next: (v, values) => {
        if (v === "") return "Enter a new password.";
        if (v === values.current) return "Choose a password different from the current one.";
        return policy.data === undefined ? null : passwordProblem(policy.data, v);
      },
      repeat: (v, values) => (v === values.next ? null : "The passwords do not match."),
      code: (v) => (mfa && v.trim() === "" ? "Enter a code from your authenticator app." : null),
    },
  });

  const submit = form.onSubmit((v) => {
    change.mutate(
      {
        current_password: v.current,
        new_password: v.next,
        ...(mfa ? { code: v.code.trim() } : {}),
      },
      {
        onSuccess: () => {
          onChanged(v.next);
        },
        onError: (e) => {
          const { field, message } = changePasswordProblem(e);
          if (field === "current_password") form.setFieldError("current", message);
          else if (field === "new_password") form.setFieldError("next", message);
          else if (field === "code") form.setFieldError("code", message);
        },
      },
    );
  });

  // A wrong current password has no field to show under when it was just typed.
  const problem = change.isError ? changePasswordProblem(change.error) : null;
  const general =
    problem !== null &&
    (problem.field === null || (problem.field === "current_password" && currentPassword !== null))
      ? problem
      : null;

  return (
    <form onSubmit={submit} noValidate>
      <Stack gap="md">
        {general !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {general.message}
          </Alert>
        )}
        {currentPassword === null && (
          <PasswordInput
            label="Current password"
            autoComplete="current-password"
            data-autofocus
            disabled={change.isPending}
            key={form.key("current")}
            {...form.getInputProps("current")}
          />
        )}
        <PasswordInput
          label="New password"
          description={policy.data === undefined ? undefined : describePolicy(policy.data)}
          autoComplete="new-password"
          data-autofocus={currentPassword !== null ? true : undefined}
          disabled={change.isPending}
          key={form.key("next")}
          {...form.getInputProps("next")}
        />
        <PasswordInput
          label="Repeat new password"
          autoComplete="new-password"
          disabled={change.isPending}
          key={form.key("repeat")}
          {...form.getInputProps("repeat")}
        />
        {mfa && (
          <TextInput
            label="Authentication code"
            description="From your authenticator app, or a recovery code."
            autoComplete="one-time-code"
            disabled={change.isPending}
            key={form.key("code")}
            {...form.getInputProps("code")}
          />
        )}
        <Group justify="flex-end" gap="sm">
          {onCancel !== undefined && (
            <Button variant="default" onClick={onCancel}>
              Cancel
            </Button>
          )}
          <Button type="submit" loading={change.isPending} fullWidth={onCancel === undefined}>
            {submitLabel}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
