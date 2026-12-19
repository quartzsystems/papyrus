// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, ROLE_PERMISSIONS, renderApp, signIn } from "../test/render";
import type { CustomRole, Roles } from "./rolesQueries";

vi.mock("../api/client", () => import("../test/apiMock"));

const HELP_DESK: CustomRole = {
  id: "0192f0c4-0000-7000-8000-0000000000c1",
  short_id: 300000001,
  name: "Help desk",
  description: "First line",
  permissions: ["users.manage", "documentation.create"],
  user_count: 2,
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
};

let roles: Roles;

beforeEach(() => {
  resetApi();
  signIn(ADA);
  roles = {
    built_in: (
      ["admin", "manager", "editor", "creator", "read_only"] as const
    ).map((role) => ({
      role,
      permissions: ROLE_PERMISSIONS[role],
      user_count: role === "admin" ? 1 : 0,
    })),
    custom: [HELP_DESK],
  };
  respondWith("GET", "/api/v1/roles", () => result(200, roles));
});

describe("Admin / Roles", () => {
  it("lists built-in roles, which open to show their permissions, and custom roles", async () => {
    const user = userEvent.setup();
    renderApp("/admin/roles");
    const builtIn = within(
      await screen.findByRole("table", { name: "Built-in roles" }),
    );
    expect(builtIn.getByText("Administrator")).toBeTruthy();
    expect(builtIn.getByText("Read-only")).toBeTruthy();
    expect(builtIn.getByText("1 user")).toBeTruthy();

    const creator = builtIn.getByRole("button", { name: "Creator" });
    expect(creator.getAttribute("aria-expanded")).toBe("false");
    await user.click(creator);
    expect(creator.getAttribute("aria-expanded")).toBe("true");
    // Creators create but do not delete.
    expect(builtIn.getAllByRole("img", { name: "Allowed" }).length).toBe(5);

    const custom = within(screen.getByRole("table", { name: "Custom roles" }));
    expect(custom.getByText("Help desk")).toBeTruthy();
    expect(custom.getByText("2 of 11")).toBeTruthy();
    expect(custom.getByText("2 users")).toBeTruthy();
  });

  it("creates a role from a built-in one, without administrator permissions", async () => {
    const user = userEvent.setup();
    let sent: unknown;
    respondWith("POST", "/api/v1/roles", (body) => {
      sent = body;
      return result(201, {
        ...HELP_DESK,
        id: "new",
        short_id: 300000002,
        name: "Night shift",
      });
    });
    renderApp("/admin/roles/new");
    expect(
      await screen.findByRole("heading", { level: 1, name: "New Role" }),
    ).toBeTruthy();
    // Administrator-only permissions are shown but cannot be chosen.
    expect(
      await screen.findByText(
        "Only administrators have these; a custom role cannot.",
      ),
    ).toBeTruthy();
    expect(screen.queryByRole("checkbox", { name: /Manage Roles/ })).toBeNull();

    await user.type(screen.getByLabelText("Name"), "Night shift");
    await user.click(
      screen.getByLabelText("Start From", { selector: "input" }),
    );
    await user.click(await screen.findByRole("option", { name: "Creator" }));
    await user.click(
      screen.getByRole("checkbox", { name: /View Activity Logs/ }),
    );
    await user.click(screen.getByRole("button", { name: "Create Role" }));

    await waitFor(() => {
      expect(sent).toBeDefined();
    });
    expect(sent).toEqual({
      name: "Night shift",
      description: "",
      permissions: [...ROLE_PERMISSIONS.creator, "activity_logs.view"],
    });
    expect(
      await screen.findByRole("table", { name: "Custom roles" }),
    ).toBeTruthy();
  });

  it("edits a role and shows a taken name at the field", async () => {
    const user = userEvent.setup();
    respondWith("PUT", "/api/v1/roles/{id}", () =>
      result(409, {
        code: "name_taken",
        detail: "Another role already has this name.",
      }),
    );
    renderApp(`/admin/roles/${String(HELP_DESK.short_id)}/edit`);
    const name = await screen.findByLabelText<HTMLInputElement>("Name");
    expect(name.value).toBe("Help desk");
    expect(
      screen.getByRole<HTMLInputElement>("checkbox", { name: /Manage Users/ })
        .checked,
    ).toBe(true);
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText("Another role already has this name."),
    ).toBeTruthy();
  });

  it("deletes a role, moving its users to the chosen role", async () => {
    const user = userEvent.setup();
    let query: unknown;
    respondWith("DELETE", "/api/v1/roles/{id}", (_body, request) => {
      query = request.params?.query;
      roles = { ...roles, custom: [] };
      return result(204);
    });
    renderApp("/admin/roles");
    await user.click(
      await screen.findByRole("button", { name: "Delete Help desk" }),
    );
    const dialog = within(
      await screen.findByRole("dialog", { name: "Delete Role" }),
    );
    expect(
      dialog.getByLabelText(/2 users have this role/, { selector: "input" }),
    ).toBeTruthy();
    await user.click(
      dialog.getByLabelText(/2 users have this role/, { selector: "input" }),
    );
    await user.click(await dialog.findByRole("option", { name: "Editor" }));
    await user.click(dialog.getByRole("button", { name: "Delete Role" }));
    await waitFor(() => {
      expect(screen.queryByRole("table", { name: "Custom roles" })).toBeNull();
    });
    expect(query).toEqual({ replacement: "editor" });
    expect(api.DELETE).toHaveBeenCalledTimes(1);
  });
});
