// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Center, Stack, Text, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { api } from "../api/client";

export const Route = createFileRoute("/")({
  component: Index,
});

function Index() {
  const health = useQuery({
    queryKey: ["health"],
    queryFn: async () => {
      const { data } = await api.GET("/api/v1/health");
      if (data === undefined) throw new Error("health check failed");
      return data;
    },
  });
  return (
    <Center h="100vh">
      <Stack align="center">
        <Title order={1}>Papyrus</Title>
        <Text c="dimmed">
          API status: {health.data?.status ?? (health.isError ? "unavailable" : "checking…")}
        </Text>
      </Stack>
    </Center>
  );
}
