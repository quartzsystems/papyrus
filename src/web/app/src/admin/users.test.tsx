// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { User } from "../auth/session";
import { api, respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, GRACE, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const GRACE_SEEN: User = { ...GRACE, last_login_at: "2026-03-04T05:06:00Z" };

let users: User[];

beforeEach(() => {
  resetApi();
  signIn(ADA);
  users = [GRACE_SEEN, ADA];
  respondWith("GET", "/api/v1/users", () => result(200, users));
});

async function openUsers() {
  const user = userEvent.setup();
  const { router } = renderApp("/admin/users");
  const table = await screen.findByRole("table", { name: "Users" });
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
    expect(grace.getByText("Member")).toBeTruthy();
    expect(grace.getByText("All Organizations")).toBeTruthy();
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
      row(table, "Ada Lovelace").getByRole<HTMLButtonElement>("button", { name: "Delete Ada Lovelace" })
        .disabled,
    ).toBe(true);

    let deleted: string | undefined;
    respondWith("DELETE", "/api/v1/users/{id}", (_body, request) => {
      deleted = request.params?.path?.id;
      users = [ADA];
      return result(204);
    });
    await user.click(row(table, "Grace Hopper").getByRole("button", { name: "Delete Grace Hopper" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Delete User" }));
    expect(dialog.getByText("Grace Hopper")).toBeTruthy();
    expect(dialog.getByText(/grace@example\.com/)).toBeTruthy();

    // Cancel first: nothing happens.
    await user.click(dialog.getByRole("button", { name: "Cancel" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(api.DELETE).not.toHaveBeenCalled();

    await user.click(row(table, "Grace Hopper").getByRole("button", { name: "Delete Grace Hopper" }));
    await user.click(
      within(await screen.findByRole("dialog", { name: "Delete User" })).getByRole("button", {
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
      const created: User = { ...GRACE, id: "new", short_id: 100000003, first_name: "Alan", last_name: "Turing", email: "alan@example.com" };
      users = [...users, created];
      return result(201, created);
    });
    await user.click(screen.getByRole("link", { name: "New" }));
    expect(await screen.findByRole("heading", { name: "New User" })).toBeTruthy();
    expect(document.title).toBe("New User — Papyrus");
    const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));
    expect(crumbs.getByRole("link", { name: "Users" }).getAttribute("href")).toBe("/admin/users");
    expect(crumbs.getByText("New User").getAttribute("aria-current")).toBe("page");

    await user.click(screen.getByRole("button", { name: "Create User" }));
    expect(screen.getByText("Enter a first name.")).toBeTruthy();
    expect(screen.getByText("Use at least 12 characters.")).toBeTruthy();
    expect(api.POST).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("First Name"), "Alan");
    await user.type(screen.getByLabelText("Last Name"), "Turing");
    await user.type(screen.getByLabelText("Email"), "alan@example.com");
    await user.type(screen.getByLabelText("Password"), "a long enough password");
    await user.click(screen.getByRole("button", { name: "Create User" }));

    expect(await screen.findByText("Alan Turing")).toBeTruthy();
    expect(sent).toEqual({
      first_name: "Alan",
      last_name: "Turing",
      email: "alan@example.com",
      role: "member",
      password: "a long enough password",
    });
    expect(screen.getByRole("table", { name: "Users" })).toBeTruthy();
  });

  it("edits a user and shows a taken email address at the field", async () => {
    const { user, table, router } = await openUsers();
    respond("PATCH", "/api/v1/users/{id}", 409, {
      code: "email_taken",
      detail: "Another user already has this e-mail address.",
    });
    await user.click(row(table, "Grace Hopper").getByRole("link", { name: "Edit Grace Hopper" }));
    expect(await screen.findByRole("heading", { name: "Edit User" })).toBeTruthy();
    expect(router.state.location.pathname).toBe(`/admin/users/${String(GRACE.short_id)}/edit`);
    const email = screen.getByLabelText<HTMLInputElement>("Email");
    expect(email.value).toBe("grace@example.com");
    expect(screen.queryByLabelText("Password")).toBeNull();
    await user.clear(email);
    await user.type(email, "ada@example.com");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Another user already has this email address.")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Edit User" })).toBeTruthy();

    // Cancel goes back to the list.
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByRole("table", { name: "Users" })).toBeTruthy();
  });

  it("does not let you change your own role", async () => {
    const { user, table } = await openUsers();
    await user.click(row(table, "Ada Lovelace").getByRole("link", { name: "Edit Ada Lovelace" }));
    await screen.findByRole("heading", { name: "Edit User" });
    expect(screen.getByText("You cannot change your own role.")).toBeTruthy();
    expect(screen.getByLabelText<HTMLInputElement>("Role", { selector: "input" }).disabled).toBe(true);
  });

  it("says so when the user to edit does not exist", async () => {
    renderApp("/admin/users/999999999/edit");
    expect(await screen.findByText("There is no such user. They may have been deleted.")).toBeTruthy();
  });
});
