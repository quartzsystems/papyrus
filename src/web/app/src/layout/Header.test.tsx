// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { queryKeys } from "../api/queryKeys";
import { api, respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, GRACE, organization, renderApp, signIn } from "../test/render";
import { isActiveTab } from "./HeaderTabs";

vi.mock("../api/client", () => import("../test/apiMock"));

beforeEach(() => {
  resetApi();
  respond("GET", "/api/v1/settings/security", 200, {
    require_mfa: false,
    password_policy: {
      min_length: 12,
      require_uppercase: false,
      require_lowercase: false,
      require_digit: false,
      require_symbol: false,
    },
  });
  respond("GET", "/api/v1/users", 200, []);
  respond("GET", "/api/v1/password-policy", 200, {
    min_length: 12,
    require_uppercase: false,
    require_lowercase: false,
    require_digit: false,
    require_symbol: false,
  });
});

async function mainNav() {
  return within(await screen.findByRole("navigation", { name: "Main" }));
}

describe("header", () => {
  it("is a header landmark with the logo linking to the dashboard", async () => {
    signIn(GRACE);
    renderApp("/organizations");
    const header = await screen.findByRole("banner");
    expect(header.tagName).toBe("HEADER");
    const brand = within(header).getByRole("link", { name: "Papyrus dashboard" });
    expect(brand.getAttribute("href")).toBe("/dashboard");
    // The full logo from sm up, the mark alone below.
    const logos = [...brand.querySelectorAll("img")].map((img) => img.getAttribute("src") ?? "");
    expect(logos).toHaveLength(2);
    expect(logos.some((src) => src.includes("papyrus-logo-on-dark"))).toBe(true);
  });

  it("shows three tabs to an admin, in order", async () => {
    signIn(ADA);
    renderApp("/dashboard");
    const nav = await mainNav();
    const tabs = nav.getAllByRole("link").map((link) => link.textContent);
    expect(tabs).toEqual(["Dashboard", "Organizations", "Admin"]);
  });

  it("hides the Admin tab from a member", async () => {
    signIn(GRACE);
    renderApp("/dashboard");
    const nav = await mainNav();
    const tabs = nav.getAllByRole("link").map((link) => link.textContent);
    expect(tabs).toEqual(["Dashboard", "Organizations"]);
  });

  it("shows the first and last name joined, with an accessible name", async () => {
    signIn(ADA);
    renderApp("/dashboard");
    const button = await screen.findByRole("button", { name: "Ada Lovelace" });
    expect(within(button).getByText("Ada Lovelace")).toBeTruthy();
  });

  it("marks the tab for the current route as the current page", async () => {
    signIn(ADA);
    renderApp("/organizations");
    const nav = await mainNav();
    const active = nav.getByRole("link", { name: "Organizations" });
    expect(active.getAttribute("aria-current")).toBe("page");
    expect(active.hasAttribute("data-active")).toBe(true);
    for (const name of ["Dashboard", "Admin"]) {
      const tab = nav.getByRole("link", { name });
      expect(tab.getAttribute("aria-current")).toBeNull();
      expect(tab.hasAttribute("data-active")).toBe(false);
    }
  });

  it("keeps Organizations active on a nested path", async () => {
    signIn(ADA);
    respond("GET", "/api/v1/organizations/{id}", 200, {
      ...organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme"),
      primary_location: null,
    });
    renderApp("/organizations/123/contacts");
    const nav = await mainNav();
    expect(nav.getByRole("link", { name: "Organizations" }).getAttribute("aria-current")).toBe("page");
    expect(await screen.findByRole("heading", { level: 1, name: "Acme" })).toBeTruthy();
  });

  it("moves the active tab when another tab is followed", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    const { router } = renderApp("/dashboard");
    const nav = await mainNav();
    await user.click(nav.getByRole("link", { name: "Organizations" }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/organizations");
    });
    expect(nav.getByRole("link", { name: "Organizations" }).getAttribute("aria-current")).toBe("page");
    expect(nav.getByRole("link", { name: "Dashboard" }).getAttribute("aria-current")).toBeNull();
    expect(document.title).toBe("Organizations — Papyrus");
  });

  it("matches tabs by path segment, not prefix", () => {
    expect(isActiveTab({ to: "/admin" }, "/admin")).toBe(true);
    expect(isActiveTab({ to: "/admin" }, "/admin/users")).toBe(true);
    expect(isActiveTab({ to: "/admin" }, "/administrators")).toBe(false);
  });
});

describe("sign out", () => {
  it("has the sidebar on the Admin page only, and only for administrators", async () => {
    signIn(ADA);
    respond("GET", "/api/v1/settings/security", 200, {
    require_mfa: false,
    password_policy: {
      min_length: 12,
      require_uppercase: false,
      require_lowercase: false,
      require_digit: false,
      require_symbol: false,
    },
  });
    const { router, unmount } = renderApp("/dashboard");
    await mainNav();
    expect(screen.queryByRole("navigation", { name: "Sidebar" })).toBeNull();
    await router.navigate({ to: "/admin" });
    await screen.findByRole("heading", { level: 1, name: "Settings" });
    const sidebar = within(screen.getByRole("navigation", { name: "Sidebar" }));
    expect(sidebar.getByRole("heading", { level: 2, name: "Admin" })).toBeTruthy();
    const settings = sidebar.getByRole("link", { name: "Settings" });
    expect(settings.getAttribute("href")).toBe("/admin/settings");
    expect(settings.getAttribute("aria-current")).toBe("page");
    await router.navigate({ to: "/organizations" });
    await screen.findByRole("heading", { name: "Organizations" });
    expect(screen.queryByRole("navigation", { name: "Sidebar" })).toBeNull();
    unmount();

    signIn(GRACE);
    renderApp("/admin");
    await screen.findByRole("heading", { name: "Not authorized" });
    expect(screen.queryByRole("navigation", { name: "Sidebar" })).toBeNull();
  });

  it("lists the Admin pages in the sidebar, and each one opens", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    respond("GET", "/api/v1/organization-types", 200, []);
    respond("GET", "/api/v1/organization-statuses", 200, []);
    const { router } = renderApp("/admin/settings");
    await screen.findByRole("heading", { level: 1, name: "Settings" });
    const sidebar = within(screen.getByRole("navigation", { name: "Sidebar" }));
    const pages = [
      ["Settings", "/admin/settings"],
      ["Users", "/admin/users"],
      ["Roles", "/admin/roles"],
      ["Groups", "/admin/groups"],
      ["Activity Logs", "/admin/activity-logs"],
      ["Import Data", "/admin/import"],
      ["Export Data", "/admin/export"],
      ["Organization Sidebar", "/admin/organization-sidebar"],
      ["Organization Types", "/admin/organization-types"],
      ["Organization Statuses", "/admin/organization-statuses"],
      ["Password Categories", "/admin/password-categories"],
      ["Document Statuses", "/admin/document-statuses"],
    ];
    expect(sidebar.getAllByRole("link").map((a) => [a.textContent, a.getAttribute("href")])).toEqual(
      pages,
    );
    for (const [name, path] of pages.slice(1)) {
      await user.click(sidebar.getByRole("link", { name }));
      expect(await screen.findByRole("heading", { level: 1, name })).toBeTruthy();
      expect(router.state.location.pathname).toBe(path);
      expect(sidebar.getByRole("link", { name }).getAttribute("aria-current")).toBe("page");
      expect(document.title).toBe(`${name ?? ""} — Papyrus`);
      const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));
      expect(crumbs.getAllByRole("link").map((a) => a.textContent)).toEqual(["Admin", name]);
    }
  });

  it("shows breadcrumbs that link to each level", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    const { router } = renderApp("/dashboard");
    const bar = () => within(screen.getByRole("navigation", { name: "Breadcrumb" }));
    await screen.findByRole("heading", { level: 1, name: "Dashboard" });
    expect(bar().getAllByRole("link").map((a) => a.textContent)).toEqual(["Dashboard"]);

    await router.navigate({ to: "/admin" });
    await screen.findByRole("heading", { level: 1, name: "Settings" });
    const [admin, settings] = bar().getAllByRole("link");
    expect([admin?.textContent, admin?.getAttribute("href")]).toEqual(["Admin", "/admin"]);
    expect([settings?.textContent, settings?.getAttribute("href")]).toEqual([
      "Settings",
      "/admin/settings",
    ]);
    expect(settings?.getAttribute("aria-current")).toBe("page");
    expect(admin?.getAttribute("aria-current")).toBeNull();

    // The Admin crumb works, and opens the section's first page.
    await router.navigate({ to: "/organizations" });
    await screen.findByRole("heading", { level: 1, name: "Organizations" });
    await router.navigate({ to: "/admin/settings" });
    await screen.findByRole("heading", { level: 1, name: "Settings" });
    await user.click(bar().getByRole("link", { name: "Admin" }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/admin/settings");
    });
  });

  it("shows the profile picture, or the default one without it", async () => {
    const url = `/api/v1/users/${ADA.id}/avatar?v=1`;
    signIn({ ...ADA, avatar_url: url });
    const { unmount } = renderApp("/dashboard");
    const button = await screen.findByRole("button", { name: "Ada Lovelace" });
    expect(button.querySelector("img")?.getAttribute("src")).toBe(url);
    unmount();

    signIn(ADA);
    renderApp("/dashboard");
    const plain = await screen.findByRole("button", { name: "Ada Lovelace" });
    expect(plain.querySelector("img")).toBeNull();
    // The default picture: the filled silhouette.
    expect(plain.querySelector(".mantine-Avatar-placeholder .tabler-icon-user-filled")).not.toBeNull();
  });

  it("ends the session, clears the cache and goes to the login page for good", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    respond("POST", "/api/v1/auth/logout", 204);
    const { router, queryClient } = renderApp("/dashboard");
    await mainNav();
    await router.navigate({ to: "/organizations" });
    await screen.findByRole("heading", { name: "Organizations" });

    await user.click(screen.getByRole("button", { name: "Ada Lovelace" }));
    const item = await screen.findByRole("menuitem", { name: "Sign out" });
    // Name and email head the menu, for narrow screens where the button shows only the icon.
    const menu = within(item.closest("[role=menu]") as HTMLElement);
    expect(menu.getByText("Ada Lovelace")).toBeTruthy();
    expect(menu.getByText("ada@example.com")).toBeTruthy();
    signIn(null);
    await user.click(item);

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(api.POST).toHaveBeenCalledWith("/api/v1/auth/logout");
    expect(queryClient.getQueryData(queryKeys.session)).toBeNull();
    expect(await screen.findByLabelText("Email")).toBeTruthy();
    expect(screen.queryByRole("banner")).toBeNull();

    // Back does not reveal the app.
    router.history.back();
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(screen.queryByRole("navigation", { name: "Main" })).toBeNull();
  });

  it("changes the password in Account Settings, with a code when two-factor is on", async () => {
    const user = userEvent.setup();
    signIn({ ...ADA, mfa_enabled: true });
    let sent: unknown;
    respondWith("POST", "/api/v1/me/password", (body) => {
      sent = body;
      return result(204);
    });
    const { router } = renderApp("/dashboard");
    await mainNav();
    await user.click(screen.getByRole("button", { name: "Ada Lovelace" }));
    await user.click(await screen.findByRole("menuitem", { name: "Account Settings" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Account Settings" })).toBeTruthy();
    expect(router.state.location.pathname).toBe("/account");
    const page = screen;
    await user.click(page.getByRole("button", { name: "Change Password" }));
    expect(page.getByText("Enter your current password.")).toBeTruthy();
    expect(page.getByText("Enter a code from your authenticator app.")).toBeTruthy();

    await user.type(page.getByLabelText("Current password"), "old password");
    await user.type(page.getByLabelText("New password"), "too short");
    await user.type(page.getByLabelText("Repeat new password"), "different");
    await user.type(page.getByLabelText("Authentication code"), "123456");
    await user.click(page.getByRole("button", { name: "Change Password" }));
    expect(page.getByText("Use at least 12 characters.")).toBeTruthy();
    expect(page.getByText("The passwords do not match.")).toBeTruthy();
    expect(sent).toBeUndefined();

    await user.clear(page.getByLabelText("New password"));
    await user.type(page.getByLabelText("New password"), "a brand new password");
    await user.clear(page.getByLabelText("Repeat new password"));
    await user.type(page.getByLabelText("Repeat new password"), "a brand new password");
    await user.click(page.getByRole("button", { name: "Change Password" }));
    expect(await screen.findByText("Your password was changed.")).toBeTruthy();
    // A fresh form, empty.
    expect(screen.getByLabelText<HTMLInputElement>("Current password").value).toBe("");
    expect(sent).toEqual({
      current_password: "old password",
      new_password: "a brand new password",
      code: "123456",
    });
  });

  it("says when the current password is wrong", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    respond("POST", "/api/v1/me/password", 401, { code: "invalid_credentials" });
    const { router } = renderApp("/account");
    const page = within(await screen.findByRole("main"));
    expect(await page.findByRole("heading", { level: 1, name: "Account Settings" })).toBeTruthy();
    expect(page.queryByLabelText("Authentication code")).toBeNull();
    await user.type(page.getByLabelText("Current password"), "wrong password");
    await user.type(page.getByLabelText("New password"), "a brand new password");
    await user.type(page.getByLabelText("Repeat new password"), "a brand new password");
    await user.click(page.getByRole("button", { name: "Change Password" }));
    expect(await page.findByText("Incorrect password.")).toBeTruthy();
    expect(router.state.location.pathname).toBe("/account");
  });

  it("lists the user's sessions and signs out another one", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    const here = {
      id: "0192f0c4-0000-7000-8000-0000000000e1",
      created_at: "2026-03-04T05:06:00Z",
      last_seen_at: "2026-03-04T06:00:00Z",
      ip: "192.0.2.10",
      user_agent: "Firefox",
      current: true,
    };
    const there = { ...here, id: "0192f0c4-0000-7000-8000-0000000000e2", ip: "198.51.100.7", current: false };
    let sessions = [here, there];
    respondWith("GET", "/api/v1/me/sessions", () => result(200, sessions));
    let ended: string | undefined;
    respondWith("DELETE", "/api/v1/me/sessions/{id}", (_body, request) => {
      ended = request.params?.path?.id;
      sessions = [here];
      return result(204);
    });
    renderApp("/dashboard");
    await mainNav();
    await user.click(screen.getByRole("button", { name: "Ada Lovelace" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sessions" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Sessions" }));
    const list = await dialog.findByRole("list", { name: "Your sessions" });
    const mine = within(within(list).getByRole("listitem", { name: "192.0.2.10, this session" }));
    expect(mine.queryByRole("button", { name: "Sign Out" })).toBeNull();
    const other = within(within(list).getByRole("listitem", { name: "198.51.100.7" }));
    await user.click(other.getByRole("button", { name: "Sign Out" }));
    await waitFor(() => {
      expect(within(list).queryByRole("listitem", { name: "198.51.100.7" })).toBeNull();
    });
    expect(ended).toBe(there.id);
  });

  it("still signs out locally when the server call fails", async () => {
    const user = userEvent.setup();
    signIn(GRACE);
    respond("POST", "/api/v1/auth/logout", 500);
    const { router } = renderApp("/dashboard");
    await user.click(await screen.findByRole("button", { name: "Grace Hopper" }));
    await user.click(await screen.findByRole("menuitem", { name: "Sign out" }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
  });
});

describe("pages", () => {
  it.each([["/dashboard", "Dashboard"]])("%s is a placeholder with its title", async (path, title) => {
    signIn(GRACE);
    renderApp(path);
    expect(await screen.findByRole("heading", { level: 1, name: title })).toBeTruthy();
    expect(screen.getByText("This section is not built yet.")).toBeTruthy();
    expect(document.title).toBe(`${title} — Papyrus`);
  });

  it("the not-found page has its title", async () => {
    signIn(GRACE);
    renderApp("/nowhere");
    expect(await screen.findByRole("heading", { name: "Page not found" })).toBeTruthy();
    expect(document.title).toBe("Page not found — Papyrus");
  });
});
