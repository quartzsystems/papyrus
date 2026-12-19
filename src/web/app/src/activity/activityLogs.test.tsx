// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result, type MockRequest } from "../test/apiMock";
import { ADA, GRACE, organization, renderApp, signIn } from "../test/render";
import { actionWords } from "./words";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp");

const entry = (over: Record<string, unknown>) => ({
  id: "0192f0c4-0000-7000-8000-0000000000f1",
  at: new Date(Date.now() - 2 * 60_000).toISOString(),
  action: "password.update",
  actor_id: ADA.id,
  actor_name: "Ada Lovelace",
  actor_avatar_url: null,
  organization: { id: ACME.id, short_id: ACME.short_id, name: "Acme Corp" },
  resource_type: "password",
  resource_id: "0192f0c4-0000-7000-8000-0000000000e1",
  resource_name: "Core Router",
  resource_short_id: 300000001,
  ip: "203.0.113.7",
  detail: {},
  ...over,
});

let queries: Record<string, unknown>[];

beforeEach(() => {
  resetApi();
  queries = [];
  respondWith("GET", "/api/v1/admin/activity-log", (_body, request: MockRequest) => {
    queries.push(request.params?.query ?? {});
    return result(200, {
      items: [
        entry({}),
        entry({
          id: "0192f0c4-0000-7000-8000-0000000000f2",
          action: "auth.login_failed",
          actor_id: null,
          actor_name: null,
          organization: null,
          resource_type: "user",
          resource_id: null,
          resource_name: null,
          resource_short_id: null,
          detail: { email: "who@example.com", reason: "bad_password" },
        }),
      ],
      total: 2,
    });
  });
  respond("GET", "/api/v1/admin/activity-log/categories", 200, ["auth", "password"]);
  respond("GET", "/api/v1/users", 200, [ADA, GRACE]);
  respond("GET", "/api/v1/organizations", 200, { items: [ACME], matching: 1, total: 1 });
});

describe("Activity Logs", () => {
  it("lists who did what, where, and filters by user and kind", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp("/admin/activity-logs");
    const table = within(
      await screen.findByRole("table", { name: "Activity log" }, { timeout: 5000 }),
    );
    expect(screen.getByText("2 entries")).toBeTruthy();
    expect(table.getByText("updated the Password")).toBeTruthy();
    expect(table.getByRole("link", { name: "Core Router" }).getAttribute("href")).toBe(
      `/organizations/${String(ACME.short_id)}/passwords/300000001`,
    );
    expect(table.getByRole("link", { name: "Acme Corp" })).toBeTruthy();
    expect(table.getAllByText("203.0.113.7")).toHaveLength(2);
    expect(table.getAllByText("2 minutes ago")).toHaveLength(2);
    // Nobody signed in: the email they tried, and what was recorded.
    expect(table.getByText("failed to sign in")).toBeTruthy();
    expect(table.getByText("who@example.com")).toBeTruthy();
    await user.click(table.getByRole("button", { name: "Details" }));
    expect(await screen.findByText(/bad_password/)).toBeTruthy();

    // A name filters by its user; the kind filter narrows further.
    await user.click(table.getByRole("button", { name: "Ada Lovelace" }));
    await waitFor(() => {
      expect(queries.at(-1)).toMatchObject({ user_id: ADA.id, page: 1 });
    });
    await user.click(screen.getByLabelText("Kind", { selector: "input" }));
    await user.click(await screen.findByRole("option", { name: "Signing in" }));
    await waitFor(() => {
      expect(queries.at(-1)).toMatchObject({ user_id: ADA.id, category: "auth" });
    });
  });

  it("is not for users without the permission", async () => {
    signIn(GRACE);
    renderApp("/admin/activity-logs");
    expect(await screen.findByRole("heading", { name: "Not authorized" })).toBeTruthy();
    expect(queries).toEqual([]);
  });
});

describe("actionWords", () => {
  it("says what an action did, by its parts or in words of its own", () => {
    expect(actionWords("document.archive")).toEqual({ verb: "archived", noun: "the Document" });
    expect(actionWords("auth.login")).toEqual({ verb: "signed in" });
    expect(actionWords("something.new")).toEqual({ verb: "something.new" });
  });
});
