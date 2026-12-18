// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { api, respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, renderApp, sessionFor, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

beforeEach(() => {
  resetApi();
  signIn(null);
});

async function openLogin(path = "/login") {
  const user = userEvent.setup();
  const app = renderApp(path);
  const email = await screen.findByLabelText("Email");
  const password = screen.getByLabelText("Password");
  return { ...app, user, email, password };
}

/** The server accepts the credentials; afterwards GET /me reports Ada. */
function acceptLogin() {
  respondWith("POST", "/api/v1/auth/login", () => {
    signIn(ADA);
    return result(200, sessionFor(ADA));
  });
}

describe("login page", () => {
  it("has the logo as its heading, labelled fields and focus on the email", async () => {
    const { email, password } = await openLogin();
    expect(screen.getByRole("heading", { level: 1, name: "Papyrus" })).toBeTruthy();
    expect(screen.getByRole("img", { name: "Papyrus" })).toBeTruthy();
    expect(document.activeElement).toBe(email);
    expect(email.getAttribute("autocomplete")).toBe("username");
    expect(password.getAttribute("autocomplete")).toBe("current-password");
    expect(screen.getByRole("button", { name: "Sign in" })).toBeTruthy();
    expect(document.title).toBe("Sign in — Papyrus");
  });

  it("links to the forgot-password page and shows the copyright", async () => {
    const { user, router } = await openLogin();
    expect(screen.getByText(`© ${String(new Date().getFullYear())} Quartz Systems`)).toBeTruthy();
    await user.click(screen.getByRole("link", { name: "Forgot password?" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "Forgot your password?" }),
    ).toBeTruthy();
    expect(router.state.location.pathname).toBe("/forgot-password");
    expect(document.title).toBe("Forgot password — Papyrus");
    expect(screen.getByText(/Quartz Systems/)).toBeTruthy();

    await user.click(screen.getByRole("link", { name: "Back to sign in" }));
    expect(await screen.findByLabelText("Password")).toBeTruthy();
    expect(router.state.location.pathname).toBe("/login");
  });

  it("sends a signed-in user away from the forgot-password page", async () => {
    signIn(ADA);
    const { router } = renderApp("/forgot-password");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/dashboard");
    });
  });

  it("shows validation errors under the fields and sends nothing", async () => {
    const { user, email } = await openLogin();
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    expect(await screen.findByText("Enter your email address.")).toBeTruthy();
    expect(screen.getByText("Enter your password.")).toBeTruthy();
    expect(email.getAttribute("aria-invalid")).toBe("true");
    const describedBy = email.getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(describedBy.split(" ").find((id) => id.includes("error")) ?? "")?.textContent).toBe(
      "Enter your email address.",
    );

    await user.type(email, "not-an-email");
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    expect(await screen.findByText("Enter a valid email address.")).toBeTruthy();
    expect(api.POST).not.toHaveBeenCalled();
  });

  it("says the credentials are wrong on 401, keeps the email and clears and focuses the password", async () => {
    respond("POST", "/api/v1/auth/login", 401, { code: "invalid_credentials" });
    const { user, email, password } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "wrong password");
    await user.keyboard("{Enter}");

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByText("Incorrect email or password.")).toBeTruthy();
    expect((email as HTMLInputElement).value).toBe("ada@example.com");
    expect((password as HTMLInputElement).value).toBe("");
    await waitFor(() => {
      expect(document.activeElement).toBe(password);
    });
    expect(api.POST).toHaveBeenCalledWith("/api/v1/auth/login", {
      body: { email: "ada@example.com", password: "wrong password" },
    });
  });

  it.each([
    [429, "Too many attempts. Try again in a few minutes."],
    [500, "Could not reach the server. Try again."],
    [503, "Could not reach the server. Try again."],
  ])("explains a %i", async (status, message) => {
    respond("POST", "/api/v1/auth/login", status);
    const { user, email, password } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "pw");
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    expect(await screen.findByText(message)).toBeTruthy();
  });

  it("explains a network failure", async () => {
    respondWith("POST", "/api/v1/auth/login", () => Promise.reject(new TypeError("Failed to fetch")));
    const { user, email, password } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "pw");
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    expect(await screen.findByText("Could not reach the server. Try again.")).toBeTruthy();
  });

  it("disables the fields while signing in", async () => {
    respondWith("POST", "/api/v1/auth/login", () => new Promise(() => undefined));
    const { user, email, password } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "pw");
    await user.click(screen.getByRole("button", { name: "Sign in" }));
    await waitFor(() => {
      expect((email as HTMLInputElement).disabled).toBe(true);
    });
    expect((password as HTMLInputElement).disabled).toBe(true);
  });

  it("goes to the dashboard after signing in", async () => {
    acceptLogin();
    const { user, email, password, router } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "right password");
    await user.keyboard("{Enter}");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/dashboard");
    });
    // GET /me again after login, then the page.
    expect(api.GET.mock.calls.filter(([path]) => path === "/api/v1/me")).toHaveLength(2);
  });

  it.each([
    ["/organizations", "/organizations"],
    ["/organizations/123?tab=sites", "/organizations/123?tab=sites"],
    ["//evil.example/steal", "/dashboard"],
    ["https://evil.example/", "/dashboard"],
    ["/\\evil.example", "/dashboard"],
  ])("honors redirect=%s only if it is a safe path", async (redirect, landing) => {
    acceptLogin();
    const { user, email, password, router } = await openLogin(
      `/login?redirect=${encodeURIComponent(redirect)}`,
    );
    await user.type(email, "ada@example.com");
    await user.type(password, "right password");
    await user.keyboard("{Enter}");
    await waitFor(() => {
      expect(router.state.location.pathname).not.toBe("/login");
    });
    expect(router.state.location.href).toBe(landing);
  });
});
