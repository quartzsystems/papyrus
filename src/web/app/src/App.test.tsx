// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createMemoryHistory } from "@tanstack/react-router";
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { createAppRouter, createQueryClient } from "./router";

vi.mock("./api/client", () => ({
  api: {
    GET: vi.fn(() =>
      Promise.resolve({
        data: { status: "ok", version: "0.0.0", build_id: "test" },
        response: new Response(null, { status: 200 }),
      }),
    ),
  },
}));

describe("App", () => {
  it("renders the index route", async () => {
    const queryClient = createQueryClient();
    const router = createAppRouter(queryClient, createMemoryHistory({ initialEntries: ["/"] }));
    render(<App queryClient={queryClient} router={router} />);
    expect(await screen.findByText("API status: ok")).toBeTruthy();
  });
});
