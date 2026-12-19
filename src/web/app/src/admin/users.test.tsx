// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { User } from "../auth/session";
import { api, respond, respondWith, resetApi, result } from "../test/apiMock";
import {
  ADA,
  GRACE,
  organization,
  organizationPage,
  renderApp,
  signIn,
} from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme");
const GLOBEX = organization("0192f0c4-0000-7000-8000-0000000000a2", "Globex");

const HELP_DESK = {
  id: "0192f0c4-0000-7000-8000-0000000000c1",
  short_id: 300000001,
  name: "Help desk",
  description: "",
  permissions: ["users.manage"],
  user_count: 0,
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
};

const ROLES = { built_in: [], custom: [HELP_DESK] };

const TIER1 = {
  id: "0192f0c4-0000-7000-8000-0000000000b1",
  short_id: 200000001,
  name: "Tier 1",
  description: "",
  auto_add_organizations: false,
  member_ids: [GRACE.id],
  organization_ids: [GLOBEX.id],
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
};

const GRACE_SEEN: User = {
  ...GRACE,
  last_login_at: "2026-03-04T05:06:00Z",
  all_organizations: false,
  organization_ids: [ACME.id],
  group_ids: [TIER1.id],
};

let users: User[];

beforeEach(() => {
  resetApi();
  signIn(ADA);
  users = [GRACE_SEEN, ADA];
  respondWith("GET", "/api/v1/users", () => result(200, users));
  respond("GET", "/api/v1/roles", 200, ROLES);
  respond("GET", "/api/v1/groups", 200, [TIER1]);
  respond(
    "GET",
    "/api/v1/organizations",
    200,
    organizationPage([ACME, GLOBEX]),
  );
  respond("GET", "/api/v1/password-policy", 200, {
    min_length: 12,
    require_uppercase: false,
    require_lowercase: false,
    require_digit: true,
    require_symbol: false,
  });
});

async function openUsers() {
  const user = userEvent.setup();
  const { router } = renderApp("/admin/users");
  const table = await screen.findByRole(
    "table",
    { name: "Users" },
    { timeout: 5000 },
  );
  return { user, table, router };
}

function row(table: HTMLElement, name: string) {
  const cell = within(table).getByText(name);
  return within(cell.closest("tr") as HTMLElement);
}

describe("Admin / Users", () => {
  it("lists the users with every column", async () => {
    const { table } = await openUsers();
    const headers = within(table)
      .getAllByRole("columnheader")
      .map((th) => th.textContent);
    expect(headers).toEqual([
      "Name",
      "Email",
      "Role",
      "Groups",
      "Organizations",
      "MFA",
      "Last Login",
      "Actions",
    ]);
    const grace = row(table, "Grace Hopper");
    expect(grace.getByText("grace@example.com")).toBeTruthy();
    expect(grace.getByText("Read-only")).toBeTruthy();
    expect(grace.getByText("Tier 1")).toBeTruthy();
    // Acme directly, Globex through Tier 1.
    expect(grace.getByText("Acme, Globex")).toBeTruthy();
    expect(grace.queryByText("Never")).toBeNull();
    const ada = row(table, "Ada Lovelace");
    expect(ada.getByText("Administrator")).toBeTruthy();
    expect(ada.getByText("Never")).toBeTruthy();
    expect(screen.getByRole("link", { name: "New" })).toBeTruthy();
    expect(document.title).toBe("Users — Papyrus");
  });

  it("deletes a user after asking, but never yourself", async () => {
    const { user, table } = await openUsers();
    expect(
      row(table, "Ada Lovelace").getByRole<HTMLButtonElement>("button", {
        name: "Delete Ada Lovelace",
      }).disabled,
    ).toBe(true);

    let deleted: string | undefined;
    respondWith("DELETE", "/api/v1/users/{id}", (_body, request) => {
      deleted = request.params?.path?.id;
      users = [ADA];
      return result(204);
    });
    await user.click(
      row(table, "Grace Hopper").getByRole("button", {
        name: "Delete Grace Hopper",
      }),
    );
    const dialog = within(
      await screen.findByRole("dialog", { name: "Delete User" }),
    );
    expect(dialog.getByText("Grace Hopper")).toBeTruthy();
    expect(dialog.getByText(/grace@example\.com/)).toBeTruthy();

    // Cancel first: nothing happens.
    await user.click(dialog.getByRole("button", { name: "Cancel" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(api.DELETE).not.toHaveBeenCalled();

    await user.click(
      row(table, "Grace Hopper").getByRole("button", {
        name: "Delete Grace Hopper",
      }),
    );
    await user.click(
      within(
        await screen.findByRole("dialog", { name: "Delete User" }),
      ).getByRole("button", {
        name: "Delete User",
      }),
    );
    await waitFor(() => {
      expect(screen.queryByText("Grace Hopper")).toBeNull();
    });
    expect(deleted).toBe(GRACE.id);
  });

  it("creates a user", async () => {
    const { user } = await openUsers();
    let sent: unknown;
    respondWith("POST", "/api/v1/users", (body) => {
      sent = body;
      const created: User = {
        ...GRACE,
        id: "new",
        short_id: 100000003,
        first_name: "Alan",
        last_name: "Turing",
        email: "alan@example.com",
      };
      users = [...users, created];
      return result(201, created);
    });
    await user.click(screen.getByRole("link", { name: "New" }));
    expect(
      await screen.findByRole("heading", { name: "New User" }),
    ).toBeTruthy();
    expect(document.title).toBe("New User — Papyrus");
    const crumbs = within(
      screen.getByRole("navigation", { name: "Breadcrumb" }),
    );
    expect(
      crumbs.getByRole("link", { name: "Users" }).getAttribute("href"),
    ).toBe("/admin/users");
    expect(crumbs.getByText("New User").getAttribute("aria-current")).toBe(
      "page",
    );

    // The password policy is shown, and checked before sending.
    expect(
      await screen.findByText(/At least 12 characters, with a digit\./),
    ).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Create User" }));
    expect(screen.getByText("Enter a first name.")).toBeTruthy();
    expect(screen.getByText("Enter a password.")).toBeTruthy();
    await user.type(screen.getByLabelText("Password"), "short");
    await user.click(screen.getByRole("button", { name: "Create User" }));
    expect(
      screen.getByText("Use at least 12 characters and a digit."),
    ).toBeTruthy();
    expect(api.POST).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("First Name"), "Alan");
    await user.type(screen.getByLabelText("Last Name"), "Turing");
    await user.type(screen.getByLabelText("Email"), "alan@example.com");
    await user.clear(screen.getByLabelText("Password"));
    await user.type(
      screen.getByLabelText("Password"),
      "a long enough password 1",
    );
    await user.click(screen.getByRole("button", { name: "Create User" }));

    expect(await screen.findByText("Alan Turing")).toBeTruthy();
    expect(sent).toEqual({
      first_name: "Alan",
      last_name: "Turing",
      email: "alan@example.com",
      role: "read_only",
      custom_role_id: null,
      all_organizations: true,
      organization_ids: [],
      group_ids: [],
      mfa_required: false,
      password: "a long enough password 1",
    });
    expect(screen.getByRole("table", { name: "Users" })).toBeTruthy();
  });

  it("edits a user and shows a taken email address at the field", async () => {
    const { user, table, router } = await openUsers();
    respond("PATCH", "/api/v1/users/{id}", 409, {
      code: "email_taken",
      detail: "Another user already has this e-mail address.",
    });
    await user.click(
      row(table, "Grace Hopper").getByRole("link", {
        name: "Edit Grace Hopper",
      }),
    );
    expect(
      await screen.findByRole("heading", { name: "Edit User" }),
    ).toBeTruthy();
    expect(router.state.location.pathname).toBe(
      `/admin/users/${String(GRACE.short_id)}/edit`,
    );
    const email = screen.getByLabelText<HTMLInputElement>("Email");
    expect(email.value).toBe("grace@example.com");
    expect(screen.queryByLabelText("Password")).toBeNull();
    await user.clear(email);
    await user.type(email, "ada@example.com");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText("Another user already has this email address."),
    ).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Edit User" })).toBeTruthy();

    // Cancel goes back to the list.
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByRole("table", { name: "Users" })).toBeTruthy();
  });

  it("shows who uses MFA and resets it from the edit page, never your own", async () => {
    users = [
      { ...GRACE_SEEN, mfa_enabled: true },
      { ...ADA, mfa_enabled: true },
    ];
    const { user, table } = await openUsers();
    expect(row(table, "Grace Hopper").getByText("On")).toBeTruthy();

    // Your own account cannot be reset or required here.
    await user.click(
      row(table, "Ada Lovelace").getByRole("link", {
        name: "Edit Ada Lovelace",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    expect(screen.queryByRole("button", { name: "Reset MFA" })).toBeNull();
    expect(
      screen.getByRole<HTMLInputElement>("switch", {
        name: /^Require two-factor/,
      }).disabled,
    ).toBe(true);
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    let reset: string | undefined;
    respondWith("POST", "/api/v1/users/{id}/mfa/reset", (_body, request) => {
      reset = request.params?.path?.id;
      users = [{ ...GRACE_SEEN, mfa_enabled: false }, ADA];
      return result(204);
    });
    await user.click(
      row(
        await screen.findByRole("table", { name: "Users" }),
        "Grace Hopper",
      ).getByRole("link", {
        name: "Edit Grace Hopper",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    await user.click(screen.getByRole("button", { name: "Reset MFA" }));
    const dialog = within(
      await screen.findByRole("dialog", {
        name: "Reset Two-Factor Authentication",
      }),
    );
    expect(dialog.getByText(/grace@example\.com/)).toBeTruthy();
    await user.click(dialog.getByRole("button", { name: "Reset MFA" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(reset).toBe(GRACE.id);
    // The page now shows it off, with nothing to reset.
    expect(
      await screen.findByText("They sign in with their password alone."),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Reset MFA" })).toBeNull();
  });

  it("gives another user a temporary password from the edit page, never yourself", async () => {
    const { user, table } = await openUsers();
    await user.click(
      row(table, "Ada Lovelace").getByRole("link", {
        name: "Edit Ada Lovelace",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    expect(screen.queryByRole("button", { name: "Reset Password" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    let sent: { id: string | undefined; body: unknown } | undefined;
    respondWith("POST", "/api/v1/users/{id}/password", (body, request) => {
      sent = { id: request.params?.path?.id, body };
      return result(204);
    });
    // The modal's form sits inside the user form in React's tree: submitting
    // it must not also save, or leave, the user form.
    let saved = false;
    respondWith("PATCH", "/api/v1/users/{id}", () => {
      saved = true;
      return result(200, GRACE_SEEN);
    });
    await user.click(
      row(
        await screen.findByRole("table", { name: "Users" }),
        "Grace Hopper",
      ).getByRole("link", {
        name: "Edit Grace Hopper",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    await user.click(screen.getByRole("button", { name: "Reset Password" }));
    const dialog = within(
      await screen.findByRole("dialog", { name: "Reset Password" }),
    );
    expect(dialog.getByText(/grace@example\.com/)).toBeTruthy();
    expect(
      dialog.getByText(/It is temporary: .* expires after 7 days\./),
    ).toBeTruthy();
    // The policy is checked before sending.
    await user.type(dialog.getByLabelText("Temporary password"), "short");
    await user.click(dialog.getByRole("button", { name: "Reset Password" }));
    expect(
      dialog.getByText("Use at least 12 characters and a digit."),
    ).toBeTruthy();
    expect(sent).toBeUndefined();
    await user.clear(dialog.getByLabelText("Temporary password"));
    await user.type(
      dialog.getByLabelText("Temporary password"),
      "a temporary password 7",
    );
    await user.click(dialog.getByRole("button", { name: "Reset Password" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(sent).toEqual({
      id: GRACE.id,
      body: { password: "a temporary password 7" },
    });
    expect(screen.getByText(/A temporary password is set/)).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Edit User" })).toBeTruthy();
    expect(saved).toBe(false);
  });

  it("emails a reset link when the instance can send email", async () => {
    respond("GET", "/api/v1/branding", 200, {
      accent: null,
      radius: "xs",
      logo_url: null,
      password_reset: true,
    });
    let sentFor: string | undefined;
    respondWith("POST", "/api/v1/users/{id}/password-reset-email", (_body, request) => {
      sentFor = request.params?.path?.id;
      return result(202);
    });
    const { user, table } = await openUsers();
    await user.click(row(table, "Grace Hopper").getByRole("link", { name: "Edit Grace Hopper" }));
    await screen.findByRole("heading", { name: "Edit User" });
    await user.click(await screen.findByRole("button", { name: "Send Reset Email" }));
    expect(
      await screen.findByText(
        "A link to choose a new password is on its way to grace@example.com. It works for 24 hours.",
      ),
    ).toBeTruthy();
    expect(sentFor).toBe(GRACE.id);
  });

  it("says a new user's password is temporary", async () => {
    const { user } = await openUsers();
    await user.click(screen.getByRole("link", { name: "New" }));
    expect(
      await screen.findByText(/It is temporary: they must choose their own/),
    ).toBeTruthy();
  });

  it("requires two-factor authentication of one user", async () => {
    const { user, table } = await openUsers();
    let sent: unknown;
    respondWith("PATCH", "/api/v1/users/{id}", (body) => {
      sent = body;
      return result(200, { ...GRACE_SEEN, mfa_required: true });
    });
    await user.click(
      row(table, "Grace Hopper").getByRole("link", {
        name: "Edit Grace Hopper",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    const required = screen.getByRole<HTMLInputElement>("switch", {
      name: /^Require two-factor/,
    });
    expect(required.checked).toBe(false);
    await user.click(required);
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(sent).toMatchObject({ mfa_required: true });
    });
  });

  it("shows your own new name in the header at once", async () => {
    const { user, table } = await openUsers();
    const renamed = { ...ADA, first_name: "Augusta" };
    respondWith("PATCH", "/api/v1/users/{id}", () => {
      signIn(renamed);
      return result(200, renamed);
    });
    await user.click(
      row(table, "Ada Lovelace").getByRole("link", {
        name: "Edit Ada Lovelace",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    const first = screen.getByLabelText("First Name");
    await user.clear(first);
    await user.type(first, "Augusta");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByRole("button", { name: "Augusta Lovelace" }),
    ).toBeTruthy();
  });

  it("does not let you change your own role", async () => {
    const { user, table } = await openUsers();
    await user.click(
      row(table, "Ada Lovelace").getByRole("link", {
        name: "Edit Ada Lovelace",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    expect(screen.getByText("You cannot change your own role.")).toBeTruthy();
    expect(
      screen.getByLabelText<HTMLInputElement>("Role", { selector: "input" })
        .disabled,
    ).toBe(true);
  });

  it("says so when the user to edit does not exist", async () => {
    renderApp("/admin/users/999999999/edit");
    expect(
      await screen.findByText(
        "There is no such user. They may have been deleted.",
      ),
    ).toBeTruthy();
  });

  it("gives a custom role, selected organizations and groups", async () => {
    const { user, table } = await openUsers();
    let sent: unknown;
    respondWith("PATCH", "/api/v1/users/{id}", (body) => {
      sent = body;
      return result(200, GRACE_SEEN);
    });
    await user.click(
      row(table, "Grace Hopper").getByRole("link", {
        name: "Edit Grace Hopper",
      }),
    );
    await screen.findByRole("heading", { name: "Edit User" });
    expect(
      screen.getByRole<HTMLInputElement>("radio", {
        name: "Selected organizations",
      }).checked,
    ).toBe(true);

    await user.click(screen.getByLabelText("Role", { selector: "input" }));
    await user.click(await screen.findByRole("option", { name: "Help desk" }));
    await user.click(
      screen.getByLabelText("Organizations", { selector: "input" }),
    );
    await user.click(await screen.findByRole("option", { name: "Globex" }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(sent).toBeDefined();
    });
    expect(sent).toMatchObject({
      role: "custom",
      custom_role_id: HELP_DESK.id,
      all_organizations: false,
      organization_ids: [ACME.id, GLOBEX.id],
      group_ids: [TIER1.id],
    });
  });
});
