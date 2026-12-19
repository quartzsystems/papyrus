// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import {
  ADA,
  GRACE,
  organization,
  organizationPage,
  renderApp,
  signIn,
} from "../test/render";
import type { Group } from "./groupsQueries";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme");

const TIER1: Group = {
  id: "0192f0c4-0000-7000-8000-0000000000b1",
  short_id: 200000001,
  name: "Tier 1",
  description: "Help desk",
  auto_add_organizations: true,
  member_ids: [GRACE.id],
  organization_ids: [ACME.id],
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
};

let groups: Group[];

beforeEach(() => {
  resetApi();
  groups = [TIER1];
  respondWith("GET", "/api/v1/groups", () => result(200, groups));
  respond("GET", "/api/v1/users", 200, [ADA, GRACE]);
  respond("GET", "/api/v1/organizations", 200, organizationPage([ACME]));
});

describe("Admin / Groups", () => {
  it("lists groups with their members and organizations", async () => {
    signIn(ADA);
    renderApp("/admin/groups");
    const table = within(await screen.findByRole("table", { name: "Groups" }));
    expect(table.getByText("Tier 1")).toBeTruthy();
    expect(table.getByText("Help desk")).toBeTruthy();
    expect(table.getByText("1 member")).toBeTruthy();
    expect(table.getByText("Acme")).toBeTruthy();
    expect(table.getByText("Auto")).toBeTruthy();
  });

  it("creates a group with members and organizations", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let sent: unknown;
    respondWith("POST", "/api/v1/groups", (body) => {
      sent = body;
      const created = {
        ...TIER1,
        id: "new",
        short_id: 200000002,
        name: "Tier 2",
      };
      groups = [...groups, created];
      return result(201, created);
    });
    renderApp("/admin/groups/new");
    expect(
      await screen.findByRole("heading", { level: 1, name: "New Group" }),
    ).toBeTruthy();
    await user.type(await screen.findByLabelText("Name"), "Tier 2");
    await user.click(screen.getByLabelText("Members", { selector: "input" }));
    await user.click(
      await screen.findByRole("option", { name: /Grace Hopper/ }),
    );
    await user.click(
      screen.getByLabelText("Organization Access", { selector: "input" }),
    );
    await user.click(await screen.findByRole("option", { name: "Acme" }));
    await user.click(screen.getByRole("button", { name: "Create Group" }));
    await waitFor(() => {
      expect(sent).toBeDefined();
    });
    expect(sent).toEqual({
      name: "Tier 2",
      description: "",
      member_ids: [GRACE.id],
      organization_ids: [ACME.id],
      auto_add_organizations: false,
    });
    expect(await screen.findByText("Tier 2")).toBeTruthy();
  });

  it("lets managers change only the groups they are in", async () => {
    signIn({ ...ADA, role: "manager" });
    groups = [
      TIER1,
      {
        ...TIER1,
        id: "mine",
        short_id: 200000003,
        name: "Mine",
        member_ids: [ADA.id],
      },
    ];
    renderApp("/admin/groups");
    const table = within(await screen.findByRole("table", { name: "Groups" }));
    expect(
      table.getByRole<HTMLButtonElement>("button", { name: "Delete Tier 1" })
        .disabled,
    ).toBe(true);
    expect(
      table.getByRole<HTMLButtonElement>("button", { name: "Delete Mine" })
        .disabled,
    ).toBe(false);
  });

  it("deletes a group after asking", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respondWith("DELETE", "/api/v1/groups/{id}", () => {
      groups = [];
      return result(204);
    });
    renderApp("/admin/groups");
    await user.click(
      await screen.findByRole("button", { name: "Delete Tier 1" }),
    );
    const dialog = within(
      await screen.findByRole("dialog", { name: "Delete Group" }),
    );
    await user.click(dialog.getByRole("button", { name: "Delete Group" }));
    expect(await screen.findByText("No groups yet.")).toBeTruthy();
  });
});
