// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result, type MockRequest } from "../test/apiMock";
import { ADA, GRACE, organization, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const CLIENT = { id: "0192f0c4-0000-7000-8000-0000000000c1", name: "Client" };
const ACTIVE = { id: "0192f0c4-0000-7000-8000-0000000000d1", name: "Active" };
const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp", {
  type: CLIENT,
  status: ACTIVE,
  favorite: true,
});
const GLOBEX = organization("0192f0c4-0000-7000-8000-0000000000a2", "Globex");

const HOME = {
  quick_notes: "CSM: Josie\nVIP contract",
  can_edit_quick_notes: true,
  password_strength: { counts: [8, 18, 18, 25, 46], total: 115 },
  health: { not_viewed: 534, stale: 3 },
  recently_viewed: [
    { kind: "document", id: "0192f0c4-0000-7000-8000-0000000000e1", short_id: 400000001, name: "VLANs" },
  ],
  recently_updated: [],
  popular_passwords: [
    { kind: "password", id: "0192f0c4-0000-7000-8000-0000000000e2", short_id: 300000001, name: "Domain Admin" },
  ],
  locations: [{ id: "0192f0c4-0000-7000-8000-0000000000e3", name: "Head Office" }],
};
const ACTIVITY = [
  {
    id: "0192f0c4-0000-7000-8000-0000000000f1",
    at: new Date(Date.now() - 3 * 3600_000).toISOString(),
    action: "password.update",
    actor_name: "Ada Lovelace",
    actor_avatar_url: null,
    item: HOME.popular_passwords[0],
  },
];

let items: ReturnType<typeof organization>[];
let queries: Record<string, unknown>[];

beforeEach(() => {
  resetApi();
  items = [ACME, GLOBEX];
  queries = [];
  respondWith("GET", "/api/v1/organizations", (_body, request: MockRequest) => {
    queries.push(request.params?.query ?? {});
    return result(200, { items, matching: items.length, total: 2 });
  });
  respond("GET", "/api/v1/organizations/shortcuts", 200, {
    recents: [{ id: GLOBEX.id, short_id: GLOBEX.short_id, name: "Globex", logo_url: null }],
    favorites: [{ id: ACME.id, short_id: ACME.short_id, name: "Acme Corp", logo_url: null }],
  });
  respond("GET", "/api/v1/organization-types", 200, [CLIENT]);
  respond("GET", "/api/v1/organization-statuses", 200, [ACTIVE]);
});

describe("Organizations", () => {
  it("shows recents, favorites and the list with a count", async () => {
    signIn(ADA);
    renderApp("/organizations");
    const recents = within(await screen.findByRole("region", { name: "Recents" }));
    expect(recents.getByText("Globex")).toBeTruthy();
    expect(recents.getByText("G")).toBeTruthy();
    const favorites = within(screen.getByRole("region", { name: "Favorites" }));
    expect(favorites.getByText("AC")).toBeTruthy();

    const table = within(await screen.findByRole("table", { name: "Organizations" }));
    expect(table.getByText("Client")).toBeTruthy();
    expect(table.getByText("Active")).toBeTruthy();
    expect(screen.getByText("2 of 2")).toBeTruthy();
    expect(
      table.getByRole("button", { name: "Remove Acme Corp from favorites" }).getAttribute("aria-pressed"),
    ).toBe("true");
    expect(
      table.getByRole("button", { name: "Add Globex to favorites" }).getAttribute("aria-pressed"),
    ).toBe("false");
    expect(document.title).toBe("Organizations — Papyrus");
  });

  it("stars an organization", async () => {
    signIn(GRACE);
    const user = userEvent.setup();
    let starred: string | undefined;
    respondWith("PUT", "/api/v1/organizations/{id}/favorite", (_body, request) => {
      starred = request.params?.path?.id;
      return result(204);
    });
    renderApp("/organizations");
    await user.click(await screen.findByRole("button", { name: "Add Globex to favorites" }));
    await waitFor(() => {
      expect(starred).toBe(GLOBEX.id);
    });
  });

  it("sorts on the server and searches", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp("/organizations");
    const table = within(await screen.findByRole("table", { name: "Organizations" }));
    const name = table.getByRole("button", { name: "Name" });
    expect(name.closest("th")?.getAttribute("aria-sort")).toBe("ascending");
    await user.click(name);
    await waitFor(() => {
      expect(queries.at(-1)).toMatchObject({ sort: "name", order: "desc" });
    });
    await user.click(table.getByRole("button", { name: "Type" }));
    await waitFor(() => {
      expect(queries.at(-1)).toMatchObject({ sort: "type", order: "asc" });
    });
    await user.click(table.getByRole("button", { name: "Favorite" }));
    await waitFor(() => {
      expect(queries.at(-1)).toMatchObject({ sort: "favorite" });
    });

    await user.type(screen.getByLabelText("Search organizations"), "glob");
    await waitFor(() => {
      expect(queries.at(-1)).toMatchObject({ q: "glob", offset: 0 });
    });
  });

  it("archives the selected organizations after asking", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const archived: string[] = [];
    respondWith("POST", "/api/v1/organizations/{id}/archive", (_body, request) => {
      const id = request.params?.path?.id ?? "";
      archived.push(id);
      items = items.filter((o) => o.id !== id);
      return result(200, {});
    });
    renderApp("/organizations");
    await user.click(await screen.findByRole("checkbox", { name: "Select all on this page" }));
    expect(screen.getByText("2 selected")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Archive" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Archive 2 Organizations" }));
    await user.click(dialog.getByRole("button", { name: "Archive 2 Organizations" }));
    await waitFor(() => {
      expect(archived).toEqual([ACME.id, GLOBEX.id]);
    });
  });

  it("hides New, Edit and Archive from read-only users", async () => {
    signIn(GRACE);
    renderApp("/organizations");
    const table = within(await screen.findByRole("table", { name: "Organizations" }));
    expect(screen.queryByRole("link", { name: "New" })).toBeNull();
    expect(table.queryByRole("link", { name: "Edit Acme Corp" })).toBeNull();
    expect(table.queryByRole("button", { name: "Archive Acme Corp" })).toBeNull();
  });

  it("creates an organization with a new type and its primary location", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let sent: unknown;
    respondWith("POST", "/api/v1/organization-types", (body) =>
      result(201, { id: "0192f0c4-0000-7000-8000-0000000000c2", name: (body as { name: string }).name }),
    );
    respondWith("POST", "/api/v1/organizations", (body) => {
      sent = body;
      return result(201, { ...organization("0192f0c4-0000-7000-8000-0000000000a3", "Initech"), primary_location: null });
    });
    renderApp("/organizations/new");
    expect(await screen.findByRole("heading", { level: 1, name: "New Organization" })).toBeTruthy();
    await user.type(await screen.findByRole("textbox", { name: "Name" }), "Initech");
    await user.type(screen.getByLabelText("Type", { selector: "input" }), "Reseller");
    await user.click(await screen.findByRole("option", { name: '+ Add "Reseller"' }));
    await user.click(screen.getByLabelText("Status", { selector: "input" }));
    await user.click(await screen.findByRole("option", { name: "Active" }));
    await user.type(screen.getByRole("textbox", { name: "Location Name" }), "Head office");
    await user.type(screen.getByRole("textbox", { name: "Address" }), "1 Main St");
    await user.click(screen.getByRole("button", { name: "Create Organization" }));
    await waitFor(() => {
      expect(sent).toBeDefined();
    });
    expect(sent).toEqual({
      name: "Initech",
      type_id: "0192f0c4-0000-7000-8000-0000000000c2",
      status_id: ACTIVE.id,
      description: "",
      primary_location: {
        name: "Head office",
        address_1: "1 Main St",
        address_2: "",
        city: "",
        region: "",
        postal_code: "",
        country: null,
      },
    });
    expect(await screen.findByRole("heading", { level: 1, name: "Organizations" })).toBeTruthy();
  });

  it("asks for a name and a primary location", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp("/organizations/new");
    await user.click(await screen.findByRole("button", { name: "Create Organization" }));
    expect(await screen.findByText("Enter a name.")).toBeTruthy();
    expect(screen.getByText("Enter a location name.")).toBeTruthy();
    expect(screen.getByText("Enter an address.")).toBeTruthy();
  });

  it("keeps people without access to every organization from creating one", async () => {
    signIn({ ...GRACE, role: "editor", all_organizations: false });
    renderApp("/organizations/new");
    expect(await screen.findByText(/not authorized/i)).toBeTruthy();
  });

  it("keeps an archived type on the organization that has it", async () => {
    signIn(ADA);
    const reseller = { id: "0192f0c4-0000-7000-8000-0000000000c9", name: "Reseller" };
    respond("GET", "/api/v1/organizations/{id}", 200, {
      ...ACME,
      type: reseller,
      primary_location: null,
    });
    renderApp(`/organizations/${String(ACME.short_id)}/edit`);
    const type = await screen.findByLabelText("Type", { selector: "input" });
    await waitFor(() => {
      expect((type as HTMLInputElement).value).toBe("Reseller");
    });
  });

  it("opens an organization at Home, with its sidebar and breadcrumbs", async () => {
    signIn(ADA);
    localStorage.clear();
    const user = userEvent.setup();
    respond("GET", "/api/v1/organizations/{id}", 200, ACME);
    respond("GET", "/api/v1/organizations/{id}/home", 200, HOME);
    const limits: unknown[] = [];
    respondWith("GET", "/api/v1/organizations/{id}/activity", (_body, request: MockRequest) => {
      limits.push(request.params?.query?.limit);
      return result(200, ACTIVITY);
    });
    const { router } = renderApp("/organizations");
    const table = within(await screen.findByRole("table", { name: "Organizations" }));
    await user.click(table.getByRole("link", { name: "Acme Corp" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Acme Corp" })).toBeTruthy();
    expect(router.state.location.pathname).toBe(`/organizations/${String(ACME.short_id)}`);
    // Status — Type under the name; Quick Notes; the dashboard; the feed.
    expect(screen.getByText("Active — Client")).toBeTruthy();
    expect(await screen.findByText(/CSM: Josie/)).toBeTruthy();
    expect(screen.getByText("115 total passwords")).toBeTruthy();
    expect(screen.getByText("534")).toBeTruthy();
    const viewed = within(screen.getByRole("region", { name: "Recently Viewed By You" }));
    expect(viewed.getByRole("link", { name: "VLANs" }).getAttribute("href")).toBe(
      `/organizations/${String(ACME.short_id)}/documents/400000001`,
    );
    const locations = within(screen.getByRole("region", { name: "Locations" }));
    expect(locations.getByText("Head Office")).toBeTruthy();
    const feed = within(await screen.findByRole("list", { name: "Activity" }));
    expect(feed.getByText("Ada Lovelace")).toBeTruthy();
    expect(feed.getByText(/updated the Password/)).toBeTruthy();
    expect(feed.getByText("3 hours ago")).toBeTruthy();
    // Six lines to start with.
    expect(limits).toEqual([6]);
    const crumbs = within(screen.getByRole("navigation", { name: "Breadcrumb" }));
    expect(crumbs.getAllByRole("link").map((a) => a.textContent)).toEqual([
      "Organizations",
      "Acme Corp",
      "Home",
    ]);

    const sidebar = within(screen.getByRole("navigation", { name: "Sidebar" }));
    expect(sidebar.getAllByRole("link").map((a) => a.textContent)).toEqual([
      "Home",
      "Contacts",
      "Locations",
      "Passwords",
      "Documents",
      "Vendors / Support",
      "Configurations",
    ]);
    expect(sidebar.getByRole("link", { name: "Home" }).getAttribute("aria-current")).toBe("page");
    await user.click(sidebar.getByRole("link", { name: "Vendors / Support" }));
    expect(await screen.findByRole("heading", { level: 2, name: "Vendors / Support" })).toBeTruthy();
    expect(document.title).toBe("Vendors / Support — Acme Corp — Papyrus");
    expect(crumbs.getAllByRole("link").map((a) => a.textContent)).toEqual([
      "Organizations",
      "Acme Corp",
      "Vendors / Support",
    ]);
    expect(sidebar.getByRole("link", { name: "Home" }).getAttribute("aria-current")).toBeNull();

    // The Primary heading collapses its entries, and stays collapsed.
    const toggle = sidebar.getByRole("button", { name: "Primary" });
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    await user.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(localStorage.getItem("papyrus.sidebar.organization.primary.collapsed")).toBe("true");
  });

  it("stars the organization and edits its Quick Notes from Home", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let favorite: string | undefined;
    let notes: unknown;
    respond("GET", "/api/v1/organizations/{id}", 200, ACME);
    respond("GET", "/api/v1/organizations/{id}/home", 200, HOME);
    respond("GET", "/api/v1/organizations/{id}/activity", 200, []);
    respondWith("DELETE", "/api/v1/organizations/{id}/favorite", () => {
      favorite = "removed";
      return result(204, undefined);
    });
    respondWith("PUT", "/api/v1/organizations/{id}/quick-notes", (body) => {
      notes = body;
      return result(200, body);
    });
    renderApp(`/organizations/${String(ACME.short_id)}`);
    const star = await screen.findByRole("button", { name: "Favorite" });
    expect(star.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("link", { name: "Edit" })).toBeTruthy();
    await user.click(star);
    await waitFor(() => {
      expect(favorite).toBe("removed");
    });

    await user.click(await screen.findByRole("button", { name: "Edit Quick Notes" }));
    const box = screen.getByRole("textbox", { name: "Quick Notes" });
    await user.clear(box);
    await user.type(box, "## CSM{enter}Josie");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(notes).toEqual({ quick_notes: "## CSM\nJosie" });
    });
    expect(screen.queryByRole("textbox", { name: "Quick Notes" })).toBeNull();
    expect(await screen.findByText("Nothing has happened here yet.")).toBeTruthy();
  });

  it("says so when the organization does not exist", async () => {
    signIn(ADA);
    respond("GET", "/api/v1/organizations/{id}", 404, {
      type: "about:blank",
      title: "Not Found",
      status: 404,
      code: "not_found",
      detail: "No such organization.",
    });
    renderApp("/organizations/999999999");
    expect(await screen.findByText(/There is no such organization/)).toBeTruthy();
  });
});
