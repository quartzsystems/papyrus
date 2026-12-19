// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const OFFERED = { accent: null, radius: "xs", logo_url: null, password_reset: true };

beforeEach(() => {
  resetApi();
  signIn(null);
});

afterEach(() => {
  window.history.replaceState(null, "", "/");
});

describe("Forgot password", () => {
  it("says whom to ask when this site cannot send email", async () => {
    renderApp("/forgot-password");
    expect(
      await screen.findByText(/Ask your Papyrus administrator to reset your password/),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Send Reset Link" })).toBeNull();
  });

  it("sends a link, saying the same whether or not the address has an account", async () => {
    const user = userEvent.setup();
    respond("GET", "/api/v1/branding", 200, OFFERED);
    const asked: unknown[] = [];
    respondWith("POST", "/api/v1/auth/password-reset", (body) => {
      asked.push(body);
      return result(202);
    });
    renderApp("/forgot-password");
    const email = await screen.findByLabelText("Email");
    await user.click(screen.getByRole("button", { name: "Send Reset Link" }));
    expect(screen.getByText("Enter your email address.")).toBeTruthy();
    await user.type(email, " ada@example.com ");
    await user.click(screen.getByRole("button", { name: "Send Reset Link" }));
    expect(
      await screen.findByText(
        "If an account uses ada@example.com, we have sent it a link to choose a new password.",
      ),
    ).toBeTruthy();
    expect(asked).toEqual([{ email: "ada@example.com" }]);
  });
});

describe("Reset password", () => {
  /** Opens the page as the emailed link does, the token after the #. */
  function openLink(token: string) {
    window.history.replaceState(null, "", `/reset-password#${token}`);
    return renderApp("/reset-password");
  }

  it("sets a new password from a working link, then sends to sign in", async () => {
    const user = userEvent.setup();
    respond("POST", "/api/v1/auth/password-reset/check", 204);
    const completed: unknown[] = [];
    let attempts = 0;
    respondWith("POST", "/api/v1/auth/password-reset/complete", (body) => {
      completed.push(body);
      attempts += 1;
      return attempts === 1
        ? result(422, {
            type: "about:blank",
            title: "Unprocessable Entity",
            status: 422,
            code: "validation_failed",
            detail: "password must contain at least 12 characters",
          })
        : result(204);
    });
    const { router } = openLink("tok123");
    const password = await screen.findByLabelText("New Password");
    // The token leaves the address bar.
    expect(window.location.hash).toBe("");

    await user.type(password, "short");
    await user.type(screen.getByLabelText("Confirm New Password"), "shorter");
    await user.click(screen.getByRole("button", { name: "Set Password" }));
    expect(screen.getByText("The passwords do not match.")).toBeTruthy();
    await user.clear(screen.getByLabelText("Confirm New Password"));
    await user.type(screen.getByLabelText("Confirm New Password"), "short");
    await user.click(screen.getByRole("button", { name: "Set Password" }));
    // The server's policy decides.
    expect(await screen.findByText("password must contain at least 12 characters")).toBeTruthy();

    await user.clear(password);
    await user.type(password, "a brand new passphrase");
    await user.clear(screen.getByLabelText("Confirm New Password"));
    await user.type(screen.getByLabelText("Confirm New Password"), "a brand new passphrase");
    await user.click(screen.getByRole("button", { name: "Set Password" }));
    expect(await screen.findByText(/Your password is set\./)).toBeTruthy();
    expect(completed.at(-1)).toEqual({ token: "tok123", password: "a brand new passphrase" });
    await user.click(screen.getByRole("link", { name: "Sign In" }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
  });

  it("says when a link has expired or was used, and offers a new one", async () => {
    respond("POST", "/api/v1/auth/password-reset/check", 410, {
      type: "about:blank",
      title: "Gone",
      status: 410,
      code: "invalid_token",
      detail: "This link has expired or has already been used. Ask for a new one.",
    });
    openLink("old");
    expect(await screen.findByText("This link has expired or has already been used.")).toBeTruthy();
    expect(screen.getByRole("link", { name: "Ask for a New Link" })).toBeTruthy();
  });

  it("says the same for a page opened without a link", async () => {
    renderApp("/reset-password");
    expect(await screen.findByText("This link has expired or has already been used.")).toBeTruthy();
  });
});
