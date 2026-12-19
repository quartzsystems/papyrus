// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { MantineProvider } from "@mantine/core";
import {
  QueryClientProvider,
  useQuery,
  type QueryClient,
} from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { useMemo, type ReactNode } from "react";
import { sessionQueryOptions } from "./auth/session";
import { CenteredLoader } from "./components/CenteredLoader";
import { ServerUnavailable } from "./components/ServerUnavailable";
import type { createAppRouter } from "./router";
import { brandingQueryOptions } from "./branding/queries";
import { COLOR_SCHEME, themeFor } from "./theme";

type AppRouter = ReturnType<typeof createAppRouter>;

interface AppProps {
  queryClient: QueryClient;
  router: AppRouter;
}

/** Providers, then the router once the session is known. */
export function App({ queryClient, router }: AppProps) {
  return (
    <QueryClientProvider client={queryClient}>
      <Themed>
        <SessionGate router={router} />
      </Themed>
    </QueryClientProvider>
  );
}

/**
 * Mantine, with the instance's accent and corners once they are known, and
 * Papyrus's own until then or if they cannot be had.
 */
function Themed({ children }: { children: ReactNode }) {
  const branding = useQuery(brandingQueryOptions);
  const theme = useMemo(() => themeFor(branding.data), [branding.data]);
  return (
    <MantineProvider
      theme={theme}
      defaultColorScheme={COLOR_SCHEME}
      forceColorScheme={COLOR_SCHEME}
      // Under Vitest: no transitions or portals, so tests see what users see.
      env={import.meta.env.MODE === "test" ? "test" : "default"}
    >
      {children}
    </MantineProvider>
  );
}

/**
 * Asks the server who is signed in before showing anything, so neither the
 * login page nor the frame flashes while that is unknown.
 */
function SessionGate({ router }: { router: AppRouter }) {
  const session = useQuery(sessionQueryOptions);
  if (session.isPending) return <CenteredLoader />;
  if (session.isError) {
    return (
      <ServerUnavailable
        onRetry={() => {
          void session.refetch();
        }}
      />
    );
  }
  return <RouterProvider router={router} />;
}
