// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Group,
  Input,
  Modal,
  PasswordInput,
  Stack,
  Text,
} from "@mantine/core";
import { IconAlertCircle, IconKey } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { displayName } from "../auth/displayName";
import {
  describePolicy,
  passwordPolicyQueryOptions,
  passwordProblem,
} from "../auth/passwordPolicy";
import type { User } from "../auth/session";
import { useResetUserPassword } from "./users";

/** What a password set by an administrator is, for the forms that set one. */
export const TEMPORARY_NOTE =
  "It is temporary: they must choose their own when they first sign in with it, and it expires after 7 days.";

/** In the user form, for someone else: giving them a temporary password. */
export function UserPasswordField({ user }: { user: User }) {
  const [open, setOpen] = useState(false);
  const [done, setDone] = useState(false);
  return (
    <Input.Wrapper label="Password" labelElement="div">
      <Stack gap="sm" mt="xs">
        <Group justify="space-between" wrap="nowrap" gap="sm">
          <Text size="sm" c="dimmed">
            {done
              ? "A temporary password is set; they are signed out everywhere."
              : "Forgot their password? Give them a temporary one."}
          </Text>
          <Button
            size="xs"
            variant="outline"
            leftSection={<IconKey size="1rem" aria-hidden />}
            onClick={() => {
              setOpen(true);
            }}
          >
            Reset Password
          </Button>
        </Group>
      </Stack>
      <ResetPasswordModal
        user={open ? user : null}
        onClose={() => {
          setOpen(false);
        }}
        onDone={() => {
          setOpen(false);
          setDone(true);
        }}
      />
    </Input.Wrapper>
  );
}

function ResetPasswordModal({
  user,
  onClose,
  onDone,
}: {
  user: User | null;
  onClose: () => void;
  onDone: () => void;
}) {
  const reset = useResetUserPassword();
  const policy = useQuery(passwordPolicyQueryOptions);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const close = () => {
    reset.reset();
    setPassword("");
    setError(null);
    onClose();
  };
  return (
    <Modal
      opened={user !== null}
      onClose={close}
      title="Reset Password"
      centered
    >
      {user !== null && (
        <form
          noValidate
          onSubmit={(e) => {
            e.preventDefault();
            // The modal is portalled out of the user form in the DOM but not in
            // React's tree: without this, the submit also saves that form.
            e.stopPropagation();
            const problem =
              password === ""
                ? "Enter a password."
                : policy.data === undefined
                  ? null
                  : passwordProblem(policy.data, password);
            setError(problem);
            if (problem !== null) return;
            reset.mutate(
              { id: user.id, password },
              {
                onSuccess: () => {
                  setPassword("");
                  onDone();
                },
              },
            );
          }}
        >
          <Stack gap="md">
            {reset.isError && (
              <Alert
                color="red"
                variant="light"
                icon={<IconAlertCircle aria-hidden />}
              >
                {reset.error.message}
              </Alert>
            )}
            <Text size="sm">
              Set a new password for <strong>{displayName(user)}</strong> (
              {user.email}). They are signed out everywhere. {TEMPORARY_NOTE}
            </Text>
            <PasswordInput
              label="Temporary password"
              description={
                policy.data === undefined
                  ? undefined
                  : describePolicy(policy.data)
              }
              autoComplete="new-password"
              data-autofocus
              value={password}
              error={error}
              onChange={(e) => {
                setPassword(e.currentTarget.value);
              }}
            />
            <Group justify="flex-end" gap="sm">
              <Button variant="default" onClick={close}>
                Cancel
              </Button>
              <Button type="submit" loading={reset.isPending}>
                Reset Password
              </Button>
            </Group>
          </Stack>
        </form>
      )}
    </Modal>
  );
}
