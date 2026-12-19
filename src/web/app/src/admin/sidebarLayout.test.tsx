// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, organization, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp");
const ALL = [
  "contacts",
  "locations",
  "passwords",
  "documents",
  "vendors",
  "configurations",
];

beforeEach(() => {
  resetApi();
  signIn(ADA);
  respond("GET", "/api/v1/settings/organization-sidebar", 200, {
    groups: [{ title: "Primary", items: ALL }],
  });
  respond("GET", "/api/v1/organizations", 200, { items: [ACME], matching: 1 });
});

describe("Admin / Organization Sidebar", () => {
  it("edits the default layout: headers, the pages under each, and hidden pages", async () => {
    const user = userEvent.setup();
    const saved: unknown[] = [];
    respondWith("PUT", "/api/v1/settings/organization-sidebar", (body) => {
      saved.push(body);
      return result(200, body);
    });
    renderApp("/admin/organization-sidebar");

    const name = await screen.findByRole(
      "textbox",
      { name: "Header name" },
      { timeout: 5000 },
    );
    await user.clear(name);
    await user.type(name, "Core");
    // Hide Configurations.
    await user.click(
      screen.getByRole("button", { name: "More for Configurations" }),
    );
    await user.click(await screen.findByRole("menuitem", { name: "Hide" }));
    const hidden = within(screen.getByRole("region", { name: "Hidden pages" }));
    expect(hidden.getByText("Configurations")).toBeTruthy();
    // A second header, with Contacts under it, first.
    await user.click(screen.getByRole("button", { name: "Add Header" }));
    await user.click(screen.getByRole("button", { name: "More for Contacts" }));
    await user.click(
      await screen.findByRole("menuitem", { name: "New Header" }),
    );
    await user.click(
      screen.getByRole("button", { name: "Move New Header up" }),
    );
    const preview = within(screen.getByRole("figure", { name: "Preview" }));
    expect(preview.getByText("New Header")).toBeTruthy();
    expect(preview.queryByText("Configurations")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(saved).toEqual([
        {
          groups: [
            { title: "New Header", items: ["contacts"] },
            {
              title: "Core",
              items: ["locations", "passwords", "documents", "vendors"],
            },
          ],
        },
      ]);
    });
  }, 15000);

  it("gives one organization a layout of its own, and puts it back on the default", async () => {
    const user = userEvent.setup();
    let customized = false;
    respondWith("GET", "/api/v1/organizations/{id}/sidebar", () =>
      result(200, { groups: [{ title: "Primary", items: ALL }], customized }),
    );
    const saved: unknown[] = [];
    respondWith("PUT", "/api/v1/organizations/{id}/sidebar", (body) => {
      saved.push(body);
      customized = true;
      return result(200, { ...(body as object), customized });
    });
    respondWith("DELETE", "/api/v1/organizations/{id}/sidebar", () => {
      customized = false;
      return result(204);
    });
    renderApp("/admin/organization-sidebar");

    await user.click(
      await screen.findByLabelText(
        "Layout For",
        { selector: "input" },
        { timeout: 5000 },
      ),
    );
    await user.click(await screen.findByRole("option", { name: "Acme Corp" }));
    expect(
      await screen.findByText(/Acme Corp shows the default layout/),
    ).toBeTruthy();
    await user.click(
      screen.getByRole("button", { name: "Customize for Acme Corp" }),
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(saved).toEqual([{ groups: [{ title: "Primary", items: ALL }] }]);
    });
    await user.click(
      await screen.findByRole("button", { name: "Use the Default Layout" }),
    );
    expect(
      await screen.findByText(/Acme Corp shows the default layout/),
    ).toBeTruthy();
  }, 15000);
});
