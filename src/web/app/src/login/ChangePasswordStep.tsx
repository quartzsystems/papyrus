// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Anchor, Center, Stack, Text, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { sessionQueryOptions } from "../auth/session";
import { ChangePasswordForm } from "../components/ChangePasswordForm";

interface Props {
  /** The password just used to sign in, or null to ask for it again. */
  password: string | null;
  /** Changed; `password` is the new one, for the step after. */
  onChanged: (password: string) => void;
  onSignOut: () => void;
}

/**
 * On the sign-in card, for a user signed in with a password someone else set:
 * they choose their own before anything else.
 */
export function ChangePasswordStep({ password, onChanged, onSignOut }: Props) {
  const session = useQuery(sessionQueryOptions);
  return (
    <Stack gap="md">
      <Stack gap={4}>
        <Title order={2} size="h4">
          Choose a new password
        </Title>
        <Text size="sm" c="dimmed">
          Your password was set by an administrator. Choose one only you know to continue.
        </Text>
      </Stack>
      <ChangePasswordForm
        currentPassword={password}
        mfa={session.data?.user.mfa_enabled ?? false}
        submitLabel="Continue"
        onChanged={onChanged}
      />
      <Center>
        <Anchor component="button" type="button" size="xs" onClick={onSignOut}>
          Sign out
        </Anchor>
      </Center>
    </Stack>
  );
}
