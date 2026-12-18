// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Stack, Text, Title } from "@mantine/core";
import { usePageTitle } from "./usePageTitle";

export function NotAuthorizedPage() {
  usePageTitle("Not authorized");
  return (
    <Stack gap="xs">
      <Title order={1}>Not authorized</Title>
      <Text c="dimmed">Your account does not have access to this page.</Text>
    </Stack>
  );
}
