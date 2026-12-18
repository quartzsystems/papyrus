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

const CHALLENGE = {
  mfa_required: true,
  methods: ["totp", "recovery_code"],
  expires_at: "2099-01-01T00:00:00Z",
};

async function passwordThen(status: number, data: unknown) {
  const opened = await openLogin();
  respond("POST", "/api/v1/auth/login", status, data);
  await opened.user.type(opened.email, "ada@example.com");
  await opened.user.type(opened.password, "right password");
  await opened.user.keyboard("{Enter}");
  return opened;
}

describe("two-factor sign-in", () => {
  it("asks for the code after the password, then signs in", async () => {
    let sent: unknown;
    respondWith("POST", "/api/v1/auth/mfa/verify", (body) => {
      sent = body;
      signIn(ADA);
      return result(200, sessionFor(ADA));
    });
    const { user, router } = await passwordThen(202, CHALLENGE);
    expect(await screen.findByRole("heading", { name: "Two-factor authentication" })).toBeTruthy();
    expect(screen.getByText(/ada@example\.com/)).toBeTruthy();
    const code = screen.getByLabelText("Authentication code");
    expect(code.getAttribute("autocomplete")).toBe("one-time-code");
    expect(document.activeElement).toBe(code);
    // Six digits are sent without pressing the button.
    await user.type(code, "123 456");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/dashboard");
    });
    expect(sent).toEqual({ code: "123 456" });
  });

  it("says when the code is wrong and lets the user try again", async () => {
    respond("POST", "/api/v1/auth/mfa/verify", 401, { code: "mfa_invalid_code" });
    const { user } = await passwordThen(202, CHALLENGE);
    const code = await screen.findByLabelText<HTMLInputElement>("Authentication code");
    await user.type(code, "000000");
    expect(await screen.findByText("That code is not correct. Try again.")).toBeTruthy();
    await waitFor(() => {
      expect(code.value).toBe("");
    });
    expect(screen.getByRole("heading", { name: "Two-factor authentication" })).toBeTruthy();
  });

  it("takes a recovery code instead", async () => {
    let sent: unknown;
    respondWith("POST", "/api/v1/auth/mfa/verify", (body) => {
      sent = body;
      signIn(ADA);
      return result(200, sessionFor(ADA));
    });
    const { user, router } = await passwordThen(202, CHALLENGE);
    await user.click(await screen.findByRole("button", { name: "Use a recovery code" }));
    const field = screen.getByLabelText("Recovery code");
    await user.type(field, "abcd-efgh-jkmn-pqrs{Enter}");
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/dashboard");
    });
    expect(sent).toEqual({ recovery_code: "abcd-efgh-jkmn-pqrs" });
  });

  it("goes back to the password when the sign-in timed out", async () => {
    respond("POST", "/api/v1/auth/mfa/verify", 401, { code: "mfa_challenge_expired" });
    const { user } = await passwordThen(202, CHALLENGE);
    await user.type(await screen.findByLabelText("Authentication code"), "123456");
    expect(
      await screen.findByText("The sign-in timed out. Enter your password again."),
    ).toBeTruthy();
    expect(screen.getByLabelText("Email")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Sign in" })).toBeTruthy();
  });
});

describe("setting up two-factor authentication when the instance requires it", () => {
  const ENROLLMENT = {
    secret: "JBSWY3DPEHPK3PXP",
    otpauth_uri:
      "otpauth://totp/Papyrus:ada%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Papyrus&algorithm=SHA1&digits=6&period=30",
    expires_at: "2099-01-01T00:00:00Z",
  };
  const CODES = Array.from({ length: 10 }, (_, i) => `AAAA-BBBB-CCCC-000${String(i)}`);

  function requireEnrollment() {
    respondWith("POST", "/api/v1/auth/login", () => {
      const session = { ...sessionFor(ADA), mfa_enrollment_required: true };
      respond("GET", "/api/v1/me", 200, session);
      return result(200, session);
    });
  }

  it("shows the QR code and key, confirms a code, then the recovery codes", async () => {
    requireEnrollment();
    let enrolledWith: unknown;
    respondWith("POST", "/api/v1/me/mfa/totp/enroll", (body) => {
      enrolledWith = body;
      return result(200, ENROLLMENT);
    });
    respondWith("POST", "/api/v1/me/mfa/totp/confirm", () => {
      signIn({ ...ADA, mfa_enabled: true });
      return result(200, { recovery_codes: CODES });
    });
    const { user, email, password, router } = await openLogin("/login?redirect=%2Forganizations");
    await user.type(email, "ada@example.com");
    await user.type(password, "right password");
    await user.keyboard("{Enter}");

    expect(
      await screen.findByRole("heading", { name: "Set up two-factor authentication" }),
    ).toBeTruthy();
    // The password from the sign-in starts the setup; it is not asked again.
    expect(
      await screen.findByRole("img", { name: "QR code to add Papyrus to your authenticator app" }),
    ).toBeTruthy();
    expect(enrolledWith).toEqual({ password: "right password" });
    expect(screen.getByLabelText("Setup key").textContent).toBe("JBSW Y3DP EHPK 3PXP");

    await user.type(screen.getByLabelText("2. Enter the 6-digit code the app shows"), "654321");
    expect(await screen.findByRole("heading", { name: "Save your recovery codes" })).toBeTruthy();
    for (const c of CODES) expect(screen.getByText(c)).toBeTruthy();
    const proceed = screen.getByRole<HTMLButtonElement>("button", { name: "Continue" });
    expect(proceed.disabled).toBe(true);
    await user.click(screen.getByLabelText("I have saved my recovery codes"));
    await user.click(proceed);
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/organizations");
    });
  });

  it("says when the confirming code is wrong", async () => {
    requireEnrollment();
    respond("POST", "/api/v1/me/mfa/totp/enroll", 200, ENROLLMENT);
    respond("POST", "/api/v1/me/mfa/totp/confirm", 422, { code: "mfa_invalid_code" });
    const { user, email, password } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "right password");
    await user.keyboard("{Enter}");
    await user.type(
      await screen.findByLabelText("2. Enter the 6-digit code the app shows"),
      "111111",
    );
    expect(
      await screen.findByText("That code is not correct. Check the app and try again."),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Save your recovery codes" })).toBeNull();
  });
});

describe("choosing a new password after signing in with a temporary one", () => {
  const POLICY = {
    min_length: 12,
    require_uppercase: false,
    require_lowercase: false,
    require_digit: false,
    require_symbol: false,
  };

  beforeEach(() => {
    respond("GET", "/api/v1/password-policy", 200, POLICY);
  });

  function requireChange(then: { mfa_enrollment_required: boolean }) {
    respondWith("POST", "/api/v1/auth/login", () => {
      const session = { ...sessionFor(ADA), password_change_required: true };
      respond("GET", "/api/v1/me", 200, session);
      return result(200, session);
    });
    let sent: unknown;
    respondWith("POST", "/api/v1/me/password", (body) => {
      sent = body;
      respond("GET", "/api/v1/me", 200, { ...sessionFor(ADA), ...then });
      return result(204);
    });
    return () => sent;
  }

  it("asks for a new one, not the current one again, then goes on", async () => {
    const sent = requireChange({ mfa_enrollment_required: false });
    const { user, email, password, router } = await openLogin("/login?redirect=%2Forganizations");
    await user.type(email, "ada@example.com");
    await user.type(password, "temporary password");
    await user.keyboard("{Enter}");

    expect(await screen.findByRole("heading", { name: "Choose a new password" })).toBeTruthy();
    expect(screen.queryByLabelText("Current password")).toBeNull();
    await user.type(screen.getByLabelText("New password"), "temporary password");
    await user.type(screen.getByLabelText("Repeat new password"), "temporary password");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(screen.getByText("Choose a password different from the current one.")).toBeTruthy();

    await user.clear(screen.getByLabelText("New password"));
    await user.type(screen.getByLabelText("New password"), "one only I know");
    await user.clear(screen.getByLabelText("Repeat new password"));
    await user.type(screen.getByLabelText("Repeat new password"), "one only I know");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/organizations");
    });
    expect(sent()).toEqual({ current_password: "temporary password", new_password: "one only I know" });
  });

  it("goes on to set up two-factor authentication when that is required too", async () => {
    requireChange({ mfa_enrollment_required: true });
    respond("POST", "/api/v1/me/mfa/totp/enroll", 200, {
      secret: "JBSWY3DPEHPK3PXP",
      otpauth_uri: "otpauth://totp/Papyrus:ada?secret=JBSWY3DPEHPK3PXP&issuer=Papyrus",
      expires_at: "2099-01-01T00:00:00Z",
    });
    const { user, email, password } = await openLogin();
    await user.type(email, "ada@example.com");
    await user.type(password, "temporary password");
    await user.keyboard("{Enter}");
    await user.type(await screen.findByLabelText("New password"), "one only I know");
    await user.type(screen.getByLabelText("Repeat new password"), "one only I know");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { name: "Set up two-factor authentication" }),
    ).toBeTruthy();
    // The new password starts the setup; it is not asked again.
    await waitFor(() => {
      expect(api.POST).toHaveBeenCalledWith("/api/v1/me/mfa/totp/enroll", {
        body: { password: "one only I know" },
      });
    });
  });

  it("sends a session that must change it from the app to the card, asking the current one", async () => {
    respond("GET", "/api/v1/me", 200, { ...sessionFor(ADA), password_change_required: true });
    const { router } = renderApp("/organizations");
    expect(await screen.findByRole("heading", { name: "Choose a new password" })).toBeTruthy();
    expect(router.state.location.pathname).toBe("/login");
    expect(router.state.location.search).toEqual({ redirect: "/organizations" });
    expect(screen.getByLabelText("Current password")).toBeTruthy();
  });
});
