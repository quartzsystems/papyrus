// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { queryKeys } from "../api/queryKeys";
import { api, respond, resetApi } from "../test/apiMock";
import { ADA, GRACE, renderApp, signIn } from "../test/render";
import { isActiveTab } from "./HeaderTabs";

vi.mock("../api/client", () => import("../test/apiMock"));

beforeEach(() => {
  resetApi();
  respond("GET", "/api/v1/admin/ping", 204);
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
    renderApp("/organizations/123");
    const nav = await mainNav();
    expect(nav.getByRole("link", { name: "Organizations" }).getAttribute("aria-current")).toBe("page");
    expect(await screen.findByRole("heading", { name: "Page not found" })).toBeTruthy();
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
  it.each([
    ["/dashboard", "Dashboard"],
    ["/organizations", "Organizations"],
  ])("%s is a placeholder with its title", async (path, title) => {
    signIn(GRACE);
    renderApp(path);
    expect(await screen.findByRole("heading", { level: 1, name: title })).toBeTruthy();
    expect(screen.getByText("This section is not built yet.")).toBeTruthy();
    expect(document.title).toBe(`${title} — Papyrus`);
  });

  it("the Admin page shows that the server accepted the check", async () => {
    signIn(ADA);
    renderApp("/admin");
    expect(await screen.findByText("Accepted")).toBeTruthy();
    expect(document.title).toBe("Admin — Papyrus");
  });

  it("the Admin page shows when the server refuses", async () => {
    signIn(ADA);
    respond("GET", "/api/v1/admin/ping", 403);
    renderApp("/admin");
    expect(await screen.findByText("Refused")).toBeTruthy();
  });

  it("the not-found page has its title", async () => {
    signIn(GRACE);
    renderApp("/nowhere");
    expect(await screen.findByRole("heading", { name: "Page not found" })).toBeTruthy();
    expect(document.title).toBe("Page not found — Papyrus");
  });
});
