// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { AppShell, Container } from "@mantine/core";
import type { ReactNode } from "react";
import classes from "./AppFrame.module.css";
import { Header, HEADER_HEIGHT } from "./Header";

/** The signed-in layout: the header bar, and the page in a centered container. */
export function AppFrame({ children }: { children: ReactNode }) {
  return (
    <AppShell header={{ height: HEADER_HEIGHT }} padding="md">
      <AppShell.Header withBorder={false} className={classes.header}>
        <Header />
      </AppShell.Header>
      <AppShell.Main>
        <Container size="lg" py="md">
          {children}
        </Container>
      </AppShell.Main>
    </AppShell>
  );
}
