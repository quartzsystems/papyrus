// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  respond,
  respondWith,
  resetApi,
  result,
  type MockRequest,
} from "../test/apiMock";
import { ADA, GRACE, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const CLIENT = {
  id: "0192f0c4-0000-7000-8000-0000000000c1",
  name: "Client",
  organization_count: 3,
};
const VENDOR = {
  id: "0192f0c4-0000-7000-8000-0000000000c2",
  name: "Vendor",
  organization_count: 1,
};

let types: (typeof CLIENT)[];

beforeEach(() => {
  resetApi();
  types = [CLIENT, VENDOR];
  respondWith("GET", "/api/v1/organization-types", () => result(200, types));
  respond("GET", "/api/v1/organization-statuses", 200, [
    {
      id: "0192f0c4-0000-7000-8000-0000000000d1",
      name: "Active",
      organization_count: 4,
    },
  ]);
});

describe("Admin / Default Types", () => {
  it("lists types with how many organizations have each, under Default Types", async () => {
    signIn(ADA);
    renderApp("/admin/organization-types");
    const table = within(
      await screen.findByRole(
        "table",
        { name: "Organization Types" },
        { timeout: 5000 },
      ),
    );
    const vendor = table.getByText("Vendor").closest("tr");
    expect(vendor?.textContent).toContain("1");
    expect(table.getByText("Client").closest("tr")?.textContent).toContain("3");
    expect(
      screen.getByRole("heading", { level: 3, name: "Default Types" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("link", { name: /Organization Statuses/ }),
    ).toBeTruthy();
  });

  it("adds, renames and archives a type", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let created: unknown;
    let renamed: MockRequest | undefined;
    let archived: MockRequest | undefined;
    respondWith("POST", "/api/v1/organization-types", (body) => {
      created = body;
      return result(201, {
        id: "new",
        name: "Reseller",
        organization_count: 0,
      });
    });
    respondWith(
      "PATCH",
      "/api/v1/organization-types/{id}",
      (_body, request) => {
        renamed = request;
        types = [CLIENT, { ...VENDOR, name: "Supplier" }];
        return result(200, types[1]);
      },
    );
    respondWith(
      "POST",
      "/api/v1/organization-types/{id}/archive",
      (_body, request) => {
        archived = request;
        types = [CLIENT];
        return result(204);
      },
    );
    respond("GET", "/api/v1/organizations", 200, {
      items: [],
      matching: 0,
      total: 0,
    });
    renderApp("/admin/organization-types");
    await screen.findByRole(
      "table",
      { name: "Organization Types" },
      { timeout: 5000 },
    );

    await user.click(screen.getByRole("button", { name: "New" }));
    const add = within(await screen.findByRole("dialog", { name: "New Type" }));
    await user.type(add.getByLabelText(/Name/), " Reseller ");
    await user.click(add.getByRole("button", { name: "Add Type" }));
    await waitFor(() => {
      expect(created).toEqual({ name: "Reseller" });
    });

    await user.click(screen.getByRole("button", { name: "Rename Vendor" }));
    const rename = within(
      await screen.findByRole("dialog", { name: "Rename Type" }),
    );
    const name = rename.getByLabelText(/Name/);
    await user.clear(name);
    await user.type(name, "Supplier");
    await user.click(rename.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(renamed).toEqual({
        params: { path: { id: VENDOR.id } },
        body: { name: "Supplier" },
      });
    });
    expect(await screen.findByText("Supplier")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Archive Supplier" }));
    const confirm = within(
      await screen.findByRole("dialog", { name: "Archive Type" }),
    );
    expect(confirm.getByText(/organization that has it keeps it/)).toBeTruthy();
    await user.click(confirm.getByRole("button", { name: "Archive Type" }));
    await waitFor(() => {
      expect(archived?.params?.path).toEqual({ id: VENDOR.id });
    });
    await waitFor(() => {
      expect(screen.queryByText("Supplier")).toBeNull();
    });
  });

  it("shows a taken name under the field", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("POST", "/api/v1/organization-types", 409, {
      type: "about:blank",
      title: "Conflict",
      status: 409,
      code: "name_taken",
      detail: "That name is already in use.",
    });
    renderApp("/admin/organization-types");
    await user.click(await screen.findByRole("button", { name: "New" }));
    const add = within(await screen.findByRole("dialog", { name: "New Type" }));
    await user.type(add.getByLabelText(/Name/), "client");
    await user.click(add.getByRole("button", { name: "Add Type" }));
    expect(
      await add.findByText("There is already a type with this name."),
    ).toBeTruthy();
  });

  it("keeps the password categories, renaming them on passwords too", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let categories = [
      {
        id: "0192f0c4-0000-7000-8000-0000000000f1",
        name: "Network",
        password_count: 2,
      },
    ];
    let renamed: MockRequest | undefined;
    respondWith("GET", "/api/v1/password-categories", () =>
      result(200, categories),
    );
    respondWith(
      "PATCH",
      "/api/v1/password-categories/{id}",
      (_body, request) => {
        renamed = request;
        categories = [
          { ...categories[0], name: "Networking" } as (typeof categories)[0],
        ];
        return result(200, categories[0]);
      },
    );
    renderApp("/admin/password-categories");
    const table = within(
      await screen.findByRole("table", { name: "Password Categories" }),
    );
    expect(table.getByRole("columnheader", { name: /Passwords/ })).toBeTruthy();
    expect(table.getByText("Network").closest("tr")?.textContent).toContain(
      "2",
    );

    await user.click(screen.getByRole("button", { name: "Rename Network" }));
    const rename = within(
      await screen.findByRole("dialog", { name: "Rename Category" }),
    );
    expect(
      rename.getByText(/Passwords in every organization that have it/),
    ).toBeTruthy();
    const name = rename.getByLabelText(/Name/);
    await user.clear(name);
    await user.type(name, "Networking");
    await user.click(rename.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(renamed).toEqual({
        params: { path: { id: "0192f0c4-0000-7000-8000-0000000000f1" } },
        body: { name: "Networking" },
      });
    });
    expect(await screen.findByText("Networking")).toBeTruthy();

    await user.click(
      screen.getByRole("button", { name: "Archive Networking" }),
    );
    const confirm = within(
      await screen.findByRole("dialog", { name: "Archive Category" }),
    );
    expect(
      confirm.getByText(/offered as a category for passwords/),
    ).toBeTruthy();
    expect(
      confirm.getByText(/The 2 passwords that have it keep it/),
    ).toBeTruthy();
  });

  it("is only for those who change settings", async () => {
    signIn(GRACE);
    renderApp("/admin/organization-types");
    expect(
      await screen.findByRole("heading", { level: 1, name: "Not authorized" }),
    ).toBeTruthy();
    expect(
      screen.queryByRole("table", { name: "Organization Types" }),
    ).toBeNull();
  });
});
