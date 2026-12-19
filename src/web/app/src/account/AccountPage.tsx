// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Button, Group, Paper, Stack, Text, Title } from "@mantine/core";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { IconAlertCircle, IconCheck, IconTrash, IconUpload } from "@tabler/icons-react";
import { useRouter } from "@tanstack/react-router";
import { useRef, useState } from "react";
import { api } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import { displayName } from "../auth/displayName";
import { useCurrentUser } from "../auth/guards";
import { refetchSession } from "../auth/session";
import { ChangePasswordForm } from "../components/ChangePasswordForm";
import { UserAvatar } from "../components/UserAvatar";
import { usePageTitle } from "../components/usePageTitle";
import { LOGO_TYPES, prepareLogo } from "../organizations/logo";

/** Sets your picture to an image already made small, or removes it with `null`. */
function useSetAvatar() {
  const queryClient = useQueryClient();
  const router = useRouter();
  return useMutation({
    mutationFn: async (image: Blob | null) => {
      if (image === null) {
        const { error, response } = await api.DELETE("/api/v1/me/avatar");
        if (!response.ok) throw new ApiProblem(response.status, error);
        return;
      }
      const { error, response } = await api.PUT("/api/v1/me/avatar", {
        // The image goes as it is, not as JSON.
        body: image as unknown as number[],
        bodySerializer: (body: unknown) => body as Blob,
        headers: { "Content-Type": image.type },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    // Everywhere your picture shows: the header and this page (from the
    // route's context, read again), the user list, the feeds.
    onSuccess: async () => {
      await refetchSession(queryClient);
      await Promise.all([
        router.invalidate(),
        queryClient.invalidateQueries({ queryKey: queryKeys.users }),
        queryClient.invalidateQueries({ queryKey: queryKeys.organizationActivity }),
        queryClient.invalidateQueries({ queryKey: queryKeys.activityLog }),
      ]);
    },
  });
}

/** Your own account: your picture and your sign-in password. */
export function AccountPage() {
  usePageTitle("Account Settings");
  const user = useCurrentUser();
  return (
    <Stack gap="md" maw="40rem">
      <Title order={1}>Account Settings</Title>
      <Picture />
      <Paper withBorder p="md">
        <Stack gap="sm">
          <Title order={2} size="h4">
            Password
          </Title>
          <PasswordSection mfa={user.mfa_enabled} />
        </Stack>
      </Paper>
    </Stack>
  );
}

function Picture() {
  const user = useCurrentUser();
  const setAvatar = useSetAvatar();
  const input = useRef<HTMLInputElement>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const message = problem ?? (setAvatar.isError ? setAvatar.error.message : null);

  const choose = async (file: File) => {
    setProblem(null);
    try {
      setAvatar.mutate(await prepareLogo(file));
    } catch (e) {
      setProblem((e as Error).message);
    }
  };

  return (
    <Paper withBorder p="md">
      <Stack gap="sm">
        <Title order={2} size="h4">
          Profile Picture
        </Title>
        <Group gap="lg" wrap="nowrap">
          <UserAvatar user={user} size="xl" />
          <Stack gap="xs">
            <Text size="sm" fw={500}>
              {displayName(user)}
            </Text>
            <Group gap="sm">
              <Button
                variant="default"
                leftSection={<IconUpload aria-hidden size="1rem" />}
                loading={setAvatar.isPending}
                onClick={() => input.current?.click()}
              >
                {user.avatar_url === null ? "Upload Picture" : "Change Picture"}
              </Button>
              {user.avatar_url !== null && (
                <Button
                  variant="default"
                  color="red"
                  leftSection={<IconTrash aria-hidden size="1rem" />}
                  disabled={setAvatar.isPending}
                  onClick={() => {
                    setProblem(null);
                    setAvatar.mutate(null);
                  }}
                >
                  Remove
                </Button>
              )}
            </Group>
            <Text size="xs" c="dimmed">
              PNG, JPEG, WebP, GIF or SVG. It is shrunk to fit.
            </Text>
          </Stack>
        </Group>
        <input
          ref={input}
          type="file"
          hidden
          accept={LOGO_TYPES.join(",")}
          aria-label="Picture file"
          onChange={(e) => {
            const file = e.currentTarget.files?.[0];
            e.currentTarget.value = "";
            if (file !== undefined) void choose(file);
          }}
        />
        {message !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {message}
          </Alert>
        )}
      </Stack>
    </Paper>
  );
}

function PasswordSection({ mfa }: { mfa: boolean }) {
  // A fresh form after each change, so the fields empty.
  const [changes, setChanges] = useState(0);
  return (
    <Stack gap="sm">
      <Text size="sm" c="dimmed">
        You stay signed in here; your other sessions are signed out.
      </Text>
      {changes > 0 && (
        <Group gap={4} c="teal">
          <IconCheck size="1rem" aria-hidden />
          <Text size="sm">Your password was changed.</Text>
        </Group>
      )}
      <ChangePasswordForm
        key={changes}
        currentPassword={null}
        mfa={mfa}
        submitLabel="Change Password"
        onChanged={() => {
          setChanges((n) => n + 1);
        }}
      />
    </Stack>
  );
}
