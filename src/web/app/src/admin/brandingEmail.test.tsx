// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));
// jsdom draws no images: the picture goes as it is.
vi.mock("../organizations/logo", async (original) => ({
  ...(await original<typeof import("../organizations/logo")>()),
  prepareLogo: (file: File) =>
    Promise.resolve(new Blob([file], { type: "image/png" })),
}));

const BRANDING = { accent: null, radius: "xs", site_url: null, logo_url: null };
const EMAIL = {
  enabled: false,
  host: "",
  port: 587,
  security: "starttls",
  auth: "password",
  username: "",
  password_set: false,
  from_address: "",
  from_name: "",
};

beforeEach(() => {
  resetApi();
  signIn({ ...ADA, mfa_enabled: true });
  respond("GET", "/api/v1/settings/security", 200, {
    require_mfa: false,
    password_policy: {
      min_length: 12,
      require_uppercase: false,
      require_lowercase: false,
      require_digit: false,
      require_symbol: false,
    },
    idle_timeout_minutes: 30,
  });
  respond("GET", "/api/v1/settings/branding", 200, BRANDING);
  respond("GET", "/api/v1/settings/email", 200, EMAIL);
});

describe("Admin / Settings / Branding", () => {
  it("sets the logo at once, and the accent, corners and site URL on Save", async () => {
    const user = userEvent.setup();
    const logoUrl = "/api/v1/branding/logo?v=1";
    respondWith("PUT", "/api/v1/settings/branding/logo", () =>
      result(200, { ...BRANDING, logo_url: logoUrl }),
    );
    const saved: unknown[] = [];
    respondWith("PUT", "/api/v1/settings/branding", (body) => {
      saved.push(body);
      return result(200, { ...(body as object), logo_url: logoUrl });
    });
    renderApp("/admin/settings");
    expect(
      await screen.findByRole("heading", { name: "Theme" }, { timeout: 5000 }),
    ).toBeTruthy();

    await user.upload(
      screen.getByLabelText("Logo file"),
      new File(["png"], "acme.png", { type: "image/png" }),
    );
    // Shown here and in the header in place of the Papyrus logo.
    await waitFor(() => {
      expect(
        document.querySelectorAll(`img[src="${logoUrl}"]`).length,
      ).toBeGreaterThanOrEqual(2);
    });
    expect(
      screen.getByRole("button", { name: "Use the Papyrus Logo" }),
    ).toBeTruthy();

    // Papyrus green is chosen until another is.
    expect(
      screen
        .getByRole("radio", { name: "Papyrus green" })
        .getAttribute("aria-checked"),
    ).toBe("true");
    await user.click(screen.getByRole("radio", { name: "Blue" }));
    await user.click(screen.getByRole("radio", { name: "Medium" }));
    await user.click(screen.getByRole("button", { name: "Use This Address" }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(saved).toEqual([
        { accent: "#3b82f6", radius: "md", site_url: window.location.origin },
      ]);
    });
    expect(await screen.findByText("Saved")).toBeTruthy();
  }, 15000);

  it("refuses a site URL that is not a web address", async () => {
    const user = userEvent.setup();
    renderApp("/admin/settings");
    const url = await screen.findByLabelText("Site URL", undefined, {
      timeout: 5000,
    });
    await user.type(url, "papyrus.example.com");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText(/Enter an address starting with https:\/\//),
    ).toBeTruthy();
  });
});

describe("Admin / Settings / Email", () => {
  async function openEmail() {
    const user = userEvent.setup();
    renderApp("/admin/settings");
    await user.click(
      await screen.findByRole("tab", { name: "Email" }, { timeout: 5000 }),
    );
    await screen.findByLabelText("Host");
    return user;
  }

  it("saves the SMTP server, keeping the password sealed, and sends a test", async () => {
    const saved: Record<string, unknown>[] = [];
    respondWith("PUT", "/api/v1/settings/email", (body) => {
      const b = body as Record<string, unknown>;
      saved.push(b);
      const { password, ...rest } = b;
      return result(200, {
        ...rest,
        password_set: password !== null || saved.length > 1,
      });
    });
    const tests: unknown[] = [];
    respondWith("POST", "/api/v1/settings/email/test", (body) => {
      tests.push(body);
      return result(204);
    });
    const user = await openEmail();
    // A test needs email on and saved.
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Send Test Email" })
        .disabled,
    ).toBe(true);

    await user.click(screen.getByRole("switch", { name: /^Send email/ }));
    await user.type(screen.getByLabelText("Host"), "smtp.example.com");
    // SSL/TLS moves the usual port along.
    await user.click(screen.getByLabelText("Security", { selector: "input" }));
    await user.click(await screen.findByRole("option", { name: "SSL/TLS" }));
    expect(screen.getByLabelText<HTMLInputElement>("Port").value).toBe("465");
    await user.type(screen.getByLabelText("Username"), "papyrus@example.com");
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Enter the password.")).toBeTruthy();
    expect(
      screen.getByText("Enter the address mail is sent from."),
    ).toBeTruthy();

    await user.type(screen.getByLabelText("Password"), "s3cret");
    await user.type(
      screen.getByLabelText("From Address"),
      "papyrus@example.com",
    );
    await user.type(screen.getByLabelText("From Name"), "IT Docs");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(saved).toEqual([
        {
          enabled: true,
          host: "smtp.example.com",
          port: 465,
          security: "tls",
          auth: "password",
          username: "papyrus@example.com",
          password: "s3cret",
          from_address: "papyrus@example.com",
          from_name: "IT Docs",
        },
      ]);
    });
    // Saved: the password is not shown again, and empty keeps it.
    expect(
      await screen.findByText(
        "A password is saved. Leave this empty to keep it.",
      ),
    ).toBeTruthy();
    expect(screen.getByLabelText<HTMLInputElement>("Password").value).toBe("");

    const test = within(
      screen.getByRole("heading", { name: "Test Message" }).closest("div") ??
        document.body,
    );
    expect(test.getByLabelText<HTMLInputElement>("Send To").value).toBe(
      ADA.email,
    );
    await user.click(screen.getByRole("button", { name: "Send Test Email" }));
    expect(
      await screen.findByText(
        `The mail server accepted the message. Check the inbox of ${ADA.email}.`,
      ),
    ).toBeTruthy();
    expect(tests).toEqual([{ to: ADA.email }]);
  }, 20000);

  it("shows why a test message failed", async () => {
    respond("GET", "/api/v1/settings/email", 200, {
      ...EMAIL,
      enabled: true,
      host: "smtp.example.com",
      password_set: true,
      username: "papyrus",
      from_address: "papyrus@example.com",
    });
    respond("POST", "/api/v1/settings/email/test", 502, {
      type: "about:blank",
      title: "Bad Gateway",
      status: 502,
      code: "smtp",
      detail:
        "The mail server refused or could not be reached: authentication failed",
    });
    const user = await openEmail();
    await user.click(screen.getByRole("button", { name: "Send Test Email" }));
    expect(await screen.findByText(/authentication failed/)).toBeTruthy();
  });
});
