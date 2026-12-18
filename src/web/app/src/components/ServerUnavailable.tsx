// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, Center, Stack, Text, Title } from "@mantine/core";
import { usePageTitle } from "./usePageTitle";

/** Shown when the session cannot even be checked (network error or 5xx). */
export function ServerUnavailable({ onRetry }: { onRetry: () => void }) {
  usePageTitle("Unavailable");
  return (
    <Center h="100dvh" p="md">
      <Stack align="center" gap="sm">
        <Title order={1} size="h3">
          Could not reach the server
        </Title>
        <Text c="dimmed">Check your connection and try again.</Text>
        <Button onClick={onRetry}>Try again</Button>
      </Stack>
    </Center>
  );
}
