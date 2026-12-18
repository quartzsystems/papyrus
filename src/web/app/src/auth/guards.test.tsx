// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { queryKeys } from "../api/queryKeys";
import {
  respond,
  respondWith,
  resetApi,
  setEnrollmentRequiredHandler,
  setUnauthorizedHandler,
} from "../test/apiMock";
import { ADA, GRACE, renderApp, sessionFor, signIn } from "../test/render";
import { installUnauthorizedHandler } from "./unauthorized";

vi.mock("../api/client", () => import("../test/apiMock"));

beforeEach(() => {
  resetApi();
});

describe("route guards", () => {
  it("sends a signed-out visitor from /dashboard to the login page and back", async () => {
    signIn(null);
    const { router } = renderApp("/dashboard");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(router.state.location.search).toEqual({ redirect: "/dashboard" });
    expect(router.state.location.href).toBe("/login?redirect=%2Fdashboard");
  });

  it.each(["/organizations", "/admin"])("guards %s the same way", async (path) => {
    signIn(null);
    const { router } = renderApp(path);
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(router.state.location.search).toEqual({ redirect: path });
  });

  it("sends a signed-out visitor from an unknown path to the login page", async () => {
    signIn(null);
    const { router } = renderApp("/no/such/page");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(router.state.location.search).toEqual({});
  });

  it("sends / to the login page or the dashboard", async () => {
    signIn(null);
    const out = renderApp("/");
    await waitFor(() => {
      expect(out.router.state.location.pathname).toBe("/login");
    });
    out.unmount();

    signIn(GRACE);
    const signedIn = renderApp("/");
    await waitFor(() => {
      expect(signedIn.router.state.location.pathname).toBe("/dashboard");
    });
  });

  it("sends a signed-in user away from the login page", async () => {
    signIn(GRACE);
    const { router } = renderApp("/login?redirect=%2Forganizations");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/dashboard");
    });
  });

  it("shows the not-authorized page to a member at /admin", async () => {
    signIn(GRACE);
    const { router } = renderApp("/admin");
    expect(await screen.findByRole("heading", { name: "Not authorized" })).toBeTruthy();
    // With no Admin page to open, /admin stays put.
    expect(router.state.location.pathname).toBe("/admin");
    expect(document.title).toBe("Not authorized — Papyrus");
  });

  it("opens Admin on the first page a manager may see", async () => {
    signIn({ ...GRACE, role: "manager" });
    respond("GET", "/api/v1/users", 200, []);
    respond("GET", "/api/v1/roles", 200, { built_in: [], custom: [] });
    respond("GET", "/api/v1/groups", 200, []);
    respond("GET", "/api/v1/organizations", 200, { items: [], matching: 0, total: 0 });
    const { router } = renderApp("/admin");
    expect(await screen.findByRole("heading", { level: 1, name: "Users" })).toBeTruthy();
    expect(router.state.location.pathname).toBe("/admin/users");
    // Settings, Roles and Export are for administrators only.
    const sidebar = within(screen.getByRole("navigation", { name: "Sidebar" }));
    expect(sidebar.queryByText("Settings")).toBeNull();
    expect(sidebar.queryByText("Roles")).toBeNull();
    expect(sidebar.getByText("Groups")).toBeTruthy();
  });

  it("lets an admin into /admin", async () => {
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
    const { router } = renderApp("/admin");
    expect(await screen.findByRole("heading", { level: 1, name: "Settings" })).toBeTruthy();
    expect(router.state.location.pathname).toBe("/admin/settings");
    expect(screen.queryByText("Not authorized")).toBeNull();
  });

  it("shows a page-not-found page inside the app to a signed-in user", async () => {
    signIn(GRACE);
    const { router } = renderApp("/organizations/123/nowhere");
    expect(await screen.findByRole("heading", { name: "Page not found" })).toBeTruthy();
    expect(router.state.location.pathname).toBe("/organizations/123/nowhere");
  });

  it("shows a loader, not the login page, while the session is unknown", () => {
    // A request that never settles.
    respondWith("GET", "/api/v1/me", () => new Promise(() => undefined));
    renderApp("/dashboard");
    expect(screen.getByLabelText("Loading")).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Papyrus" })).toBeNull();
  });
});

describe("a 401 inside the app", () => {
  it("clears the cache and goes to the login page with the way back", async () => {
    signIn(GRACE);
    const { router, queryClient } = renderApp("/organizations?page=2");
    expect(await screen.findByRole("heading", { name: "Organizations" })).toBeTruthy();
    installUnauthorizedHandler(queryClient, router);
    queryClient.setQueryData(["something", "else"], 42);

    const handler = setUnauthorizedHandler.mock.calls[0]?.[0] as (r: Request) => void;
    handler(new Request("http://localhost/api/v1/organizations"));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(router.state.location.search).toEqual({ redirect: "/organizations?page=2" });
    expect(queryClient.getQueryData(queryKeys.session)).toBeNull();
    expect(queryClient.getQueryData(["something", "else"])).toBeUndefined();
  });

  it("is left alone for the login request and while signed out", async () => {
    signIn(null);
    const { router, queryClient } = renderApp("/login");
    await screen.findByRole("heading", { name: "Papyrus" });
    installUnauthorizedHandler(queryClient, router);
    const handler = setUnauthorizedHandler.mock.calls[0]?.[0] as (r: Request) => void;
    handler(new Request("http://localhost/api/v1/auth/login"));
    handler(new Request("http://localhost/api/v1/me"));
    expect(router.state.location.search).toEqual({});
  });

  it("is left alone for a wrong password or code while signed in", async () => {
    signIn(GRACE);
    const { router, queryClient } = renderApp("/organizations");
    expect(await screen.findByRole("heading", { name: "Organizations" })).toBeTruthy();
    installUnauthorizedHandler(queryClient, router);
    const handler = setUnauthorizedHandler.mock.calls[0]?.[0] as (r: Request) => void;
    handler(new Request("http://localhost/api/v1/me/mfa/totp/enroll"));
    handler(new Request("http://localhost/api/v1/auth/mfa/verify"));
    expect(router.state.location.pathname).toBe("/organizations");
    expect(queryClient.getQueryData(queryKeys.session)).not.toBeNull();
  });
});

describe("two-factor authentication required by the instance", () => {
  it("sends a user without it to the login card to set it up, then back", async () => {
    respond("GET", "/api/v1/me", 200, { ...sessionFor(GRACE), mfa_enrollment_required: true });
    const { router } = renderApp("/organizations?page=2");
    expect(
      await screen.findByRole("heading", { name: "Set up two-factor authentication" }),
    ).toBeTruthy();
    expect(router.state.location.pathname).toBe("/login");
    expect(router.state.location.search).toEqual({ redirect: "/organizations?page=2" });
    // The password is asked again: this page did not see it.
    expect(screen.getByLabelText("Password")).toBeTruthy();
  });

  it("goes there when a request is refused for it", async () => {
    signIn(GRACE);
    const { router, queryClient } = renderApp("/organizations");
    expect(await screen.findByRole("heading", { name: "Organizations" })).toBeTruthy();
    installUnauthorizedHandler(queryClient, router);
    respond("GET", "/api/v1/me", 200, { ...sessionFor(GRACE), mfa_enrollment_required: true });
    const handler = setEnrollmentRequiredHandler.mock.calls[0]?.[0] as () => void;
    handler();
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(router.state.location.search).toEqual({ redirect: "/organizations" });
    expect(
      await screen.findByRole("heading", { name: "Set up two-factor authentication" }),
    ).toBeTruthy();
  });
});
