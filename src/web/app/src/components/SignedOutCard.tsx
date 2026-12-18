// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Center, Paper, Stack, Text } from "@mantine/core";
import type { ReactNode } from "react";

/**
 * The frame of the signed-out pages (sign in, forgot password): one card in
 * the middle of the page, with the copyright centered under it. `wide` makes
 * room for a QR code or a list of recovery codes.
 */
export function SignedOutCard({ children, wide = false }: { children: ReactNode; wide?: boolean }) {
  return (
    <Center mih="100dvh" p="md">
      <Stack gap="xs" w="100%" maw={wide ? "26rem" : "22rem"}>
        <Paper bg="dark.8" shadow="md" p="xl">
          {children}
        </Paper>
        <Text size="xs" c="dimmed" ta="center">
          © {new Date().getFullYear()} Quartz Systems
        </Text>
      </Stack>
    </Center>
  );
}
