// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, GRACE, renderApp, sessionFor, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const DEFAULTS = {
  require_mfa: false,
  password_policy: {
    min_length: 12,
    require_uppercase: false,
    require_lowercase: false,
    require_digit: false,
    require_symbol: false,
  },
  idle_timeout_minutes: 30,
};

/** The switch's name includes its description. */
const REQUIRE_MFA = /^Require two-factor authentication for all users/;

beforeEach(() => {
  resetApi();
  signIn({ ...ADA, mfa_enabled: true });
  respond("GET", "/api/v1/settings/security", 200, DEFAULTS);
  respond("GET", "/api/v1/settings/branding", 200, {
    accent: null,
    radius: "xs",
    site_url: null,
    logo_url: null,
  });
});

async function openSettings() {
  const user = userEvent.setup();
  const { router } = renderApp("/admin/settings");
  expect(
    await screen.findByRole("heading", { level: 1, name: "Settings" }),
  ).toBeTruthy();
  await user.click(screen.getByRole("tab", { name: "Security" }));
  await screen.findByLabelText("Minimum Length");
  return { user, router };
}

describe("Admin / Settings", () => {
  it("opens at Branding, before Security and Email", async () => {
    renderApp("/admin/settings");
    const tabs = await screen.findAllByRole("tab");
    expect(tabs.map((t) => t.textContent)).toEqual([
      "Branding",
      "Security",
      "Email",
    ]);
    expect(tabs[0]?.getAttribute("aria-selected")).toBe("true");
    expect(await screen.findByRole("heading", { name: "Theme" })).toBeTruthy();
  });

  it("has a Security tab with the current settings", async () => {
    await openSettings();
    expect(document.title).toBe("Settings — Papyrus");
    expect(
      screen
        .getByRole("tab", { name: "Security" })
        .getAttribute("aria-selected"),
    ).toBe("true");
    expect(
      screen.getByRole<HTMLInputElement>("switch", { name: REQUIRE_MFA })
        .checked,
    ).toBe(false);
    expect(
      screen.getByLabelText<HTMLInputElement>("Minimum Length").value,
    ).toBe("12");
    expect(
      screen.getByText("New passwords: At least 12 characters."),
    ).toBeTruthy();
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled,
    ).toBe(true);
  });

  it("requires MFA and tightens the password policy", async () => {
    let sent: unknown;
    respondWith("PUT", "/api/v1/settings/security", (body) => {
      sent = body;
      return result(200, body);
    });
    const { user } = await openSettings();
    await user.click(screen.getByRole("switch", { name: REQUIRE_MFA }));
    const length = screen.getByLabelText("Minimum Length");
    await user.clear(length);
    await user.type(length, "16");
    await user.click(screen.getByLabelText("Require a digit (0–9)"));
    await user.click(screen.getByLabelText("Require a symbol, such as ! or #"));
    expect(
      screen.getByText(
        "New passwords: At least 16 characters, with a digit and a symbol.",
      ),
    ).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved")).toBeTruthy();
    expect(sent).toEqual({
      require_mfa: true,
      password_policy: {
        min_length: 16,
        require_uppercase: false,
        require_lowercase: false,
        require_digit: true,
        require_symbol: true,
      },
      idle_timeout_minutes: 30,
    });
  });

  it("sets the idle timeout, from 5 to 720 minutes", async () => {
    let sent: unknown;
    respondWith("PUT", "/api/v1/settings/security", (body) => {
      sent = body;
      return result(200, body);
    });
    const { user } = await openSettings();
    const idle = screen.getByLabelText<HTMLInputElement>("Idle Timeout");
    expect(idle.value).toBe("30");
    await user.clear(idle);
    await user.type(idle, "721");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText("Enter a number from 5 to 720."),
    ).toBeTruthy();
    expect(sent).toBeUndefined();
    await user.clear(idle);
    await user.type(idle, "60");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Saved")).toBeTruthy();
    expect(sent).toEqual({ ...DEFAULTS, idle_timeout_minutes: 60 });
  });

  it("Cancel puts back what was saved", async () => {
    const { user } = await openSettings();
    const cancel = screen.getByRole<HTMLButtonElement>("button", {
      name: "Cancel",
    });
    expect(cancel.disabled).toBe(true);
    await user.click(screen.getByRole("switch", { name: REQUIRE_MFA }));
    const length = screen.getByLabelText<HTMLInputElement>("Minimum Length");
    await user.clear(length);
    await user.type(length, "20");
    expect(cancel.disabled).toBe(false);
    await user.click(cancel);
    expect(length.value).toBe("12");
    expect(
      screen.getByRole<HTMLInputElement>("switch", { name: REQUIRE_MFA })
        .checked,
    ).toBe(false);
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled,
    ).toBe(true);
    expect(cancel.disabled).toBe(true);
  });

  it("refuses a minimum length out of range", async () => {
    const { user } = await openSettings();
    const length = screen.getByLabelText("Minimum Length");
    await user.clear(length);
    await user.type(length, "6");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText("Enter a number from 8 to 128."),
    ).toBeTruthy();
  });

  it("warns an administrator without MFA, then sends them to set it up", async () => {
    signIn(ADA);
    respondWith("PUT", "/api/v1/settings/security", (body) => {
      respond("GET", "/api/v1/me", 200, {
        ...sessionFor(ADA),
        mfa_enrollment_required: true,
      });
      return result(200, body);
    });
    const { user, router } = await openSettings();
    await user.click(screen.getByRole("switch", { name: REQUIRE_MFA }));
    expect(
      screen.getByText(
        /You have not set up two-factor authentication yourself/,
      ),
    ).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/login");
    });
    expect(router.state.location.search).toEqual({
      redirect: "/admin/settings",
    });
    expect(
      await screen.findByRole("heading", {
        name: "Set up two-factor authentication",
      }),
    ).toBeTruthy();
  });

  it("is only for those who change settings", async () => {
    signIn(GRACE);
    renderApp("/admin/settings");
    expect(await screen.findByText("Not authorized")).toBeTruthy();
  });
});
