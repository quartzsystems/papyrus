// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, GRACE, organization, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp");
const ORG = String(ACME.short_id);
const NETWORK = {
  id: "0192f0c4-0000-7000-8000-0000000000f1",
  short_id: 500000001,
  parent_id: null,
  name: "Network",
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
};

function password(
  id: string,
  name: string,
  extra: Record<string, unknown> = {},
) {
  return {
    id,
    short_id: 200000000 + Number.parseInt(id.slice(-4), 16),
    organization_id: ACME.id,
    folder_id: null,
    name,
    username: "",
    url: "",
    type: "general",
    category: "",
    has_password: true,
    has_otp: false,
    strength: 3,
    password_changed_at: "2026-02-01T12:00:00Z",
    created_at: "2026-01-01T00:00:00Z",
    updated_at: "2026-01-01T00:00:00Z",
    archived_at: null,
    ...extra,
  };
}

const ROUTER = password("0192f0c4-0000-7000-8000-0000000000b1", "Core Router", {
  folder_id: NETWORK.id,
  username: "admin",
  url: "10.0.0.1:8443",
  category: "Network",
  has_otp: true,
});
const WIFI = password("0192f0c4-0000-7000-8000-0000000000b2", "Guest Wi-Fi", {
  category: "Wireless",
});
/** As GET /passwords/{id} answers. */
function detail(
  p: ReturnType<typeof password>,
  extra: Record<string, unknown> = {},
) {
  return {
    ...p,
    notes: "",
    folder_name: null,
    folder_short_id: null,
    access: "organization",
    access_user_ids: [],
    access_group_ids: [],
    created_by: ADA.id,
    ...extra,
  };
}

/** A saved version, as GET /passwords/{id}/revisions lists it. */
function revision(version: number, createdAt: string, live = false) {
  return {
    id: `0192f0c4-0000-7000-8000-${String(version).padStart(12, "0")}`,
    version_id: version,
    created_at: createdAt,
    created_by: ADA.id,
    created_by_name: "Ada Lovelace",
    live,
  };
}

const OLD = password("0192f0c4-0000-7000-8000-0000000000b3", "Old VPN", {
  archived_at: "2026-03-01T00:00:00Z",
});

/** What was last copied; user-event's setup() stands in for the clipboard. */
const copied = () => navigator.clipboard.readText();

beforeEach(() => {
  resetApi();
  respond("GET", "/api/v1/organizations/{id}", 200, {
    ...ACME,
    primary_location: null,
    password_count: 2,
  });
  respond("GET", "/api/v1/organizations/{id}/password-access", 200, {
    users: [{ id: GRACE.id, name: "Grace Hopper", email: GRACE.email }],
    groups: [{ id: "0192f0c4-0000-7000-8000-0000000000e1", name: "Tier 1" }],
  });
  respond("GET", "/api/v1/organizations/{id}/passwords", 200, {
    folders: [NETWORK],
    passwords: [ROUTER, WIFI, OLD],
    categories: ["Network", "Wireless"],
    standard_categories: ["Email", "network"],
  });
  // The sidebar's sections, empty unless a test says otherwise.
  respond("GET", "/api/v1/passwords/{id}/attachments", 200, []);
  respond("GET", "/api/v1/passwords/{id}/related-items", 200, []);
  respond("GET", "/api/v1/passwords/{id}/revisions", 200, [
    revision(300000001, "2026-02-01T12:00:00Z", true),
  ]);
});

describe("Passwords", () => {
  it("lists folders and passwords under its own heading, with a count", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp(`/organizations/${ORG}/passwords`);
    expect(
      await screen.findByRole("heading", { level: 1, name: "Passwords" }),
    ).toBeTruthy();
    // No organization header above it.
    expect(screen.queryByRole("heading", { name: "Acme Corp" })).toBeNull();

    const table = within(
      await screen.findByRole("table", { name: "Passwords" }),
    );
    expect(table.getByText("Network")).toBeTruthy();
    expect(table.getByText("1 Password")).toBeTruthy();
    // The sidebar counts them.
    const sidebar = within(screen.getByRole("navigation", { name: "Sidebar" }));
    expect(sidebar.getByRole("link", { name: /^Passwords\s*2$/ })).toBeTruthy();
    expect(table.getByText("Guest Wi-Fi")).toBeTruthy();
    // In its folder, and archived: neither at the top.
    expect(table.queryByText("Core Router")).toBeNull();
    expect(table.queryByText("Old VPN")).toBeNull();
    expect(screen.getByText("1 of 3")).toBeTruthy();

    await user.click(
      screen.getByRole("checkbox", { name: "Include Archived" }),
    );
    expect(table.getByText("Old VPN")).toBeTruthy();
    expect(table.getByText("Archived")).toBeTruthy();
    expect(screen.getByText("2 of 3")).toBeTruthy();
    expect(table.getByRole("button", { name: "Restore Old VPN" })).toBeTruthy();

    // Searching looks in folders too.
    await user.type(
      screen.getByRole("textbox", { name: "Search passwords" }),
      "router",
    );
    expect(table.getByText("Core Router")).toBeTruthy();
    expect(
      table.getByRole("img", { name: "Has a one-time password" }),
    ).toBeTruthy();
    expect(screen.getByText("1 of 3")).toBeTruthy();
  });

  it("opens a folder, and copies a username and a password", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let reveals = 0;
    respondWith("POST", "/api/v1/passwords/{id}/reveal", () => {
      reveals += 1;
      return result(200, { password: "s3cret!" });
    });
    renderApp(`/organizations/${ORG}/passwords`);
    const table = within(
      await screen.findByRole("table", { name: "Passwords" }),
    );
    await user.click(table.getByRole("link", { name: "Network" }));
    // The folder is named in the breadcrumb bar; the heading stays.
    const crumbs = within(
      screen.getByRole("navigation", { name: "Breadcrumb" }),
    );
    expect(
      (await crumbs.findByRole("link", { name: "Network" })).getAttribute(
        "aria-current",
      ),
    ).toBe("page");
    expect(
      screen.getByRole("heading", { level: 1, name: "Passwords" }),
    ).toBeTruthy();
    const inFolder = within(screen.getByRole("table", { name: "Passwords" }));
    expect(inFolder.getByText("Core Router")).toBeTruthy();
    expect(inFolder.queryByText("Guest Wi-Fi")).toBeNull();

    await user.click(
      inFolder.getByRole("button", { name: "Copy username of Core Router" }),
    );
    await waitFor(async () => {
      expect(await copied()).toBe("admin");
    });
    await user.click(
      inFolder.getByRole("button", { name: "Copy password of Core Router" }),
    );
    await waitFor(async () => {
      expect(await copied()).toBe("s3cret!");
    });
    expect(reveals).toBe(1);
    const open = inFolder.getByRole("link", {
      name: "Open Core Router in a new tab",
    });
    expect(open.getAttribute("href")).toBe("https://10.0.0.1:8443");
    expect(open.getAttribute("rel")).toBe("noopener noreferrer");
  });

  it.each([
    ["page", ""],
    ["edit page", "/edit"],
  ])(
    "names the folders a password is in in the breadcrumbs, on its %s",
    async (_, page) => {
      signIn(ADA);
      respond(
        "GET",
        "/api/v1/passwords/{id}",
        200,
        detail(ROUTER, {
          folder_name: "Network",
          folder_short_id: NETWORK.short_id,
        }),
      );
      renderApp(
        `/organizations/${ORG}/passwords/${String(ROUTER.short_id)}${page}`,
      );
      const crumbs = within(
        await screen.findByRole("navigation", { name: "Breadcrumb" }),
      );
      const network = await crumbs.findByRole("link", { name: "Network" });
      expect(network.getAttribute("href")).toContain(
        `folder=${String(NETWORK.short_id)}`,
      );
      const trail = crumbs.getAllByRole("link").map((l) => l.textContent);
      const at = trail.indexOf("Passwords");
      expect(trail.slice(at, at + 3)).toEqual([
        "Passwords",
        "Network",
        "Core Router",
      ]);
    },
  );

  it("creates and renames folders from New and the folder's pencil", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const sent: unknown[] = [];
    respondWith(
      "POST",
      "/api/v1/organizations/{id}/password-folders",
      (body) => {
        sent.push(body);
        return result(201, {
          ...NETWORK,
          id: "0192f0c4-0000-7000-8000-0000000000f2",
          short_id: 500000012,
          name: "Servers",
        });
      },
    );
    respondWith("PATCH", "/api/v1/password-folders/{id}", (body) => {
      sent.push(body);
      return result(200, { ...NETWORK, name: "Networking" });
    });
    renderApp(`/organizations/${ORG}/passwords`);
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.click(await screen.findByRole("menuitem", { name: "Folder" }));
    const dialog = within(
      await screen.findByRole("dialog", { name: "New Folder" }),
    );
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "Servers");
    await user.click(dialog.getByRole("button", { name: "Create Folder" }));
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    await user.click(
      screen.getByRole("button", { name: "Rename folder Network" }),
    );
    const rename = within(
      await screen.findByRole("dialog", { name: "Rename Folder" }),
    );
    const name = rename.getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Networking");
    await user.click(rename.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(sent).toEqual([
        { name: "Servers", parent_id: null },
        { name: "Networking" },
      ]);
    });
  });

  it("creates a password with files and related items, and opens it", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const calls: string[] = [];
    let sent: Record<string, unknown> | undefined;
    respondWith("POST", "/api/v1/organizations/{id}/passwords", (body) => {
      calls.push("create");
      sent = body as Record<string, unknown>;
      return result(201, detail(WIFI));
    });
    respondWith(
      "POST",
      "/api/v1/passwords/{id}/attachments",
      (_body, request) => {
        calls.push(
          `attach ${String(request.params?.path?.id)} ${String(request.params?.query?.name)}`,
        );
        return result(201, {});
      },
    );
    respondWith("POST", "/api/v1/passwords/{id}/related-items", (body, request) => {
      const b = body as { item_id: string };
      calls.push(`relate ${String(request.params?.path?.id)} ${b.item_id}`);
      return result(201, {});
    });
    respond("GET", "/api/v1/organizations/{id}/items", 200, [
      {
        item_type: "password",
        item_id: ROUTER.id,
        short_id: ROUTER.short_id,
        name: "Core Router",
        detail: "Network",
        archived: false,
      },
    ]);
    respond("GET", "/api/v1/passwords/{id}", 200, detail(WIFI));
    renderApp(
      `/organizations/${ORG}/passwords?folder=${String(NETWORK.short_id)}`,
    );
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.click(await screen.findByRole("menuitem", { name: "Password" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: "Create Password" }),
    ).toBeTruthy();
    // It goes in the folder it was created from, without asking.
    expect(screen.queryByRole("textbox", { name: "Folder" })).toBeNull();
    await user.type(
      screen.getByRole("textbox", { name: "Name" }),
      "Guest Wi-Fi",
    );
    await user.type(
      screen.getByLabelText(/^Password/, { selector: "input" }),
      "password",
    );
    expect(
      screen.getByRole("img", { name: "Password strength: Very Weak" }),
    ).toBeTruthy();

    // The Admin list first, then this organization's own, each once.
    await user.click(screen.getByLabelText("Category", { selector: "input" }));
    const listbox = within(await screen.findByRole("listbox"));
    expect(listbox.getAllByRole("option").map((o) => o.textContent)).toEqual([
      "Email",
      "network",
      "Wireless",
    ]);
    expect(listbox.getByText("Standard")).toBeTruthy();
    expect(listbox.getByText("Used in this organization")).toBeTruthy();
    await user.click(listbox.getByRole("option", { name: "Wireless" }));

    // Files and related items are held until Save.
    const aside = within(
      screen.getByRole("complementary", { name: "Password sidebar" }),
    );
    await user.upload(
      aside.getByLabelText("Files to attach"),
      new File(["hello"], "notes.txt", { type: "text/plain" }),
    );
    expect(aside.getByText("notes.txt")).toBeTruthy();
    await user.click(aside.getByRole("button", { name: "Add Related Item" }));
    await user.click(aside.getByLabelText("Item", { selector: "input" }));
    await user.click(await screen.findByRole("option", { name: /Core Router/ }));
    expect(aside.getByText("Core Router")).toBeTruthy();
    expect(calls).toEqual([]);

    // Security, in the same sidebar as a saved password's and closed as
    // there: shared with a user by name.
    const toggle = aside.getByRole("button", { name: "Security" });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    await user.click(toggle);
    const security = within(aside.getByRole("region", { name: "Security" }));
    expect(
      await security.findByRole("radio", {
        name: /All users with access to Acme Corp/,
      }),
    ).toBeTruthy();
    await user.click(security.getByRole("radio", { name: /Specific groups/ }));
    await user.click(security.getByLabelText("Users", { selector: "input" }));
    await user.click(
      await screen.findByRole("option", { name: /Grace Hopper/ }),
    );

    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: /^Guest Wi-Fi/ }),
    ).toBeTruthy();
    expect(sent).toMatchObject({
      name: "Guest Wi-Fi",
      password: "password",
      folder_id: NETWORK.id,
      category: "Wireless",
      otp_secret: null,
      access: "specific",
      access_user_ids: [GRACE.id],
      access_group_ids: [],
    });
    expect(calls).toEqual([
      "create",
      `attach ${WIFI.id} notes.txt`,
      `relate ${WIFI.id} ${ROUTER.id}`,
    ]);
  });

  it("keeps a created password's page open when a file fails, without saving it twice", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let created = 0;
    respondWith("POST", "/api/v1/organizations/{id}/passwords", () => {
      created += 1;
      return result(201, detail(WIFI));
    });
    respond("POST", "/api/v1/passwords/{id}/attachments", 500, {
      title: "Internal Server Error",
      status: 500,
      detail: "Disk full",
    });
    respond("GET", "/api/v1/passwords/{id}", 200, detail(WIFI));
    renderApp(`/organizations/${ORG}/passwords/new`);
    await user.type(
      await screen.findByRole("textbox", { name: "Name" }),
      "Guest Wi-Fi",
    );
    const aside = within(
      screen.getByRole("complementary", { name: "Password sidebar" }),
    );
    await user.upload(
      aside.getByLabelText("Files to attach"),
      new File(["hello"], "notes.txt", { type: "text/plain" }),
    );
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByText(/Guest Wi-Fi was saved\./)).toBeTruthy();
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Save" }).disabled,
    ).toBe(true);
    expect(created).toBe(1);
    await user.click(screen.getByRole("button", { name: "Open Password" }));
    expect(
      await screen.findByRole("heading", { level: 1, name: /^Guest Wi-Fi/ }),
    ).toBeTruthy();
  });

  it("shows a password's page: strength, values on request, notes and when it changed", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond(
      "GET",
      "/api/v1/passwords/{id}",
      200,
      detail(ROUTER, {
        notes: "Rack 2, top unit.",
        folder_name: "Network",
        folder_short_id: NETWORK.short_id,
      }),
    );
    respond("POST", "/api/v1/passwords/{id}/reveal", 200, {
      password: "s3cret!",
    });
    respond("POST", "/api/v1/passwords/{id}/otp", 200, {
      code: "123456",
      seconds_remaining: 20,
      period: 30,
    });
    renderApp(`/organizations/${ORG}/passwords/${String(ROUTER.short_id)}`);
    // The category follows the name, as in the list.
    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "Core Router Network",
      }),
    ).toBeTruthy();
    expect(document.title).toContain("Core Router");
    expect(
      screen.getByRole("img", { name: "Password strength: Strong" }),
    ).toBeTruthy();
    expect(screen.queryByText("s3cret!")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show Password" }));
    expect(await screen.findByText("s3cret!")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Hide Password" }));
    expect(screen.queryByText("s3cret!")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show OTP" }));
    expect(await screen.findByText("123 456")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Copy OTP" }));
    await waitFor(async () => {
      expect(await copied()).toBe("123456");
    });

    expect(screen.getByRole("heading", { name: "Notes" })).toBeTruthy();
    expect(screen.getByText("Rack 2, top unit.")).toBeTruthy();
    expect(screen.getByText("Password Changed")).toBeTruthy();
    expect(screen.getByText(/ago$/)).toBeTruthy();
    // Its folder is in the breadcrumbs, not among its fields.
    expect(screen.queryByText("Folder")).toBeNull();
    const sidebar = within(
      screen.getByRole("complementary", { name: "Password sidebar" }),
    );
    expect(sidebar.getByRole("link", { name: "Edit" })).toBeTruthy();
    expect(sidebar.getByRole("button", { name: "Archive" })).toBeTruthy();
  });

  it("shows the one-time password only when there is one", async () => {
    signIn(ADA);
    respond("GET", "/api/v1/passwords/{id}", 200, detail(WIFI));
    renderApp(`/organizations/${ORG}/passwords/${String(WIFI.short_id)}`);
    expect(
      await screen.findByRole("heading", { level: 1, name: /^Guest Wi-Fi/ }),
    ).toBeTruthy();
    expect(screen.getByText("Password Strength")).toBeTruthy();
    expect(screen.queryByText("One-Time Password")).toBeNull();
    expect(screen.queryByRole("button", { name: "Show OTP" })).toBeNull();
  });

  it("lists attachments, related items and revisions beside the password, and uploads files", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("GET", "/api/v1/passwords/{id}", 200, detail(ROUTER));
    respond("GET", "/api/v1/passwords/{id}/attachments", 200, [
      {
        id: "0192f0c4-0000-7000-8000-0000000000c1",
        name: "rack diagram.pdf",
        size: 2_500_000,
        content_type: "application/pdf",
        created_at: "2026-02-01T12:00:00Z",
        created_by: ADA.id,
        created_by_name: "Ada Lovelace",
        download_url:
          "/api/v1/attachments/0192f0c4-0000-7000-8000-0000000000c1/download",
      },
    ]);
    respond("GET", "/api/v1/passwords/{id}/related-items", 200, [
      {
        id: "0192f0c4-0000-7000-8000-0000000000d1",
        item_type: "password",
        item_id: WIFI.id,
        short_id: WIFI.short_id,
        name: "Guest Wi-Fi",
        detail: "Wireless",
        archived: false,
      },
    ]);
    respond("GET", "/api/v1/passwords/{id}/revisions", 200, [
      revision(300000002, "2026-08-20T11:58:00Z", true),
      revision(300000001, "2026-08-20T11:57:00Z"),
    ]);
    const uploads: unknown[] = [];
    respondWith(
      "POST",
      "/api/v1/passwords/{id}/attachments",
      (_body, request) => {
        uploads.push(request.params?.query);
        return result(201, {});
      },
    );
    renderApp(`/organizations/${ORG}/passwords/${String(ROUTER.short_id)}`);
    const sidebar = within(
      await screen.findByRole("complementary", { name: "Password sidebar" }),
    );

    const file = await sidebar.findByRole("link", { name: "rack diagram.pdf" });
    expect(file.getAttribute("href")).toBe(
      "/api/v1/attachments/0192f0c4-0000-7000-8000-0000000000c1/download",
    );
    expect(sidebar.getByText("2.4 MB")).toBeTruthy();
    expect(sidebar.getByText(/Maximum file size of 512 MB each/)).toBeTruthy();
    await user.upload(
      sidebar.getByLabelText("Files to attach"),
      new File(["hello"], "notes.txt", { type: "text/plain" }),
    );
    await waitFor(() => {
      expect(uploads).toEqual([{ name: "notes.txt" }]);
    });

    const wifi = await sidebar.findByRole("link", { name: "Guest Wi-Fi" });
    expect(wifi.getAttribute("href")).toBe(
      `/organizations/${ORG}/passwords/${String(WIFI.short_id)}`,
    );

    // The live version is current; an older one is addressed by its version id.
    const versions = await sidebar.findAllByRole("link", { name: /2026/ });
    expect(versions).toHaveLength(2);
    expect(versions[0]?.getAttribute("aria-current")).toBe("page");
    expect(versions[1]?.getAttribute("href")).toBe(
      `/organizations/${ORG}/passwords/${String(ROUTER.short_id)}?version_id=300000001`,
    );

    // Security starts closed.
    const security = sidebar.getByRole("button", { name: "Security" });
    expect(security.getAttribute("aria-expanded")).toBe("false");
  });

  it("relates any item of the organization, grouped by kind", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("GET", "/api/v1/passwords/{id}", 200, detail(ROUTER));
    respond("GET", "/api/v1/organizations/{id}/items", 200, [
      {
        item_type: "password",
        item_id: ROUTER.id,
        short_id: ROUTER.short_id,
        name: "Core Router",
        detail: "Network",
        archived: false,
      },
      {
        item_type: "password",
        item_id: WIFI.id,
        short_id: WIFI.short_id,
        name: "Guest Wi-Fi",
        detail: "Wireless",
        archived: false,
      },
      {
        item_type: "location",
        item_id: "0192f0c4-0000-7000-8000-0000000000a7",
        short_id: null,
        name: "Head Office",
        detail: "Springfield",
        archived: false,
      },
    ]);
    let sent: unknown;
    respondWith("POST", "/api/v1/passwords/{id}/related-items", (body) => {
      sent = body;
      return result(201, {});
    });
    renderApp(`/organizations/${ORG}/passwords/${String(ROUTER.short_id)}`);
    const sidebar = within(
      await screen.findByRole("complementary", { name: "Password sidebar" }),
    );
    await user.click(
      await sidebar.findByRole("button", { name: "Add Related Item" }),
    );
    await user.click(sidebar.getByLabelText("Item", { selector: "input" }));
    const listbox = within(await screen.findByRole("listbox"));
    expect(listbox.getByText("Passwords")).toBeTruthy();
    expect(listbox.getByText("Locations")).toBeTruthy();
    // Not the password itself.
    expect(listbox.queryByRole("option", { name: /Core Router/ })).toBeNull();
    await user.click(
      listbox.getByRole("option", { name: "Head Office (Springfield)" }),
    );
    await waitFor(() => {
      expect(sent).toEqual({
        item_type: "location",
        item_id: "0192f0c4-0000-7000-8000-0000000000a7",
      });
    });
  });

  it("collapses the sidebar to its icons with counts, and opens it again", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("GET", "/api/v1/passwords/{id}", 200, detail(WIFI));
    respond("GET", "/api/v1/passwords/{id}/revisions", 200, [
      revision(300000002, "2026-08-20T11:58:00Z", true),
      {
        ...revision(300000001, "2026-08-20T11:57:00Z"),
        created_by: null,
        created_by_name: null,
      },
    ]);
    renderApp(`/organizations/${ORG}/passwords/${String(WIFI.short_id)}`);
    const aside = within(
      await screen.findByRole("complementary", { name: "Password sidebar" }),
    );
    // A version saved by no one known shows no name, not "Unknown".
    expect(await aside.findAllByText("Ada Lovelace")).toHaveLength(1);
    expect(aside.queryByText("Unknown")).toBeNull();

    await user.click(
      aside.getByRole("button", { name: "Collapse password sidebar" }),
    );
    expect(
      await aside.findByRole("button", { name: "Revisions: 2" }),
    ).toBeTruthy();
    expect(aside.getByRole("button", { name: "Attachments: 0" })).toBeTruthy();
    expect(aside.queryByRole("button", { name: "Archive" })).toBeNull();
    expect(localStorage.getItem("papyrus.aside.collapsed")).toBe("true");
    await user.click(aside.getByRole("button", { name: "Revisions: 2" }));
    expect(await aside.findByRole("button", { name: "Archive" })).toBeTruthy();
    expect(
      aside
        .getByRole("separator", { name: "Resize password sidebar" })
        .getAttribute("aria-valuenow"),
    ).toBe("420");
  });

  it("shows a saved version and replaces the live one with it", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("GET", "/api/v1/passwords/{id}", 200, detail(ROUTER));
    respond("GET", "/api/v1/passwords/{id}/revisions", 200, [
      revision(300000002, "2026-08-20T11:58:00Z", true),
      revision(300000001, "2026-08-20T11:57:00Z"),
    ]);
    respond("GET", "/api/v1/passwords/{id}/revisions/{version_id}", 200, {
      revision: revision(300000001, "2026-08-20T11:57:00Z"),
      password: detail(ROUTER, { name: "Old Router", has_otp: false }),
    });
    const revealed: unknown[] = [];
    respondWith("POST", "/api/v1/passwords/{id}/reveal", (_body, request) => {
      revealed.push(request.params?.query);
      return result(200, { password: "older!" });
    });
    let restored: unknown;
    respondWith(
      "POST",
      "/api/v1/passwords/{id}/revisions/{version_id}/restore",
      (_body, request) => {
        restored = request.params?.path;
        return result(200, detail(ROUTER));
      },
    );
    renderApp(
      `/organizations/${ORG}/passwords/${String(ROUTER.short_id)}?version_id=300000001`,
    );
    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "Old Router Network",
      }),
    ).toBeTruthy();
    expect(
      screen.getByText(/You are viewing the Password version from/),
    ).toBeTruthy();
    expect(screen.queryByText("One-Time Password")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Show Password" }));
    expect(await screen.findByText("older!")).toBeTruthy();
    expect(revealed).toEqual([{ version_id: 300000001 }]);

    await user.click(
      screen.getByRole("button", {
        name: "Replace live version with this version now.",
      }),
    );
    await waitFor(() => {
      expect(restored).toEqual({ id: ROUTER.id, version_id: 300000001 });
    });
    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "Core Router Network",
      }),
    ).toBeTruthy();
    expect(
      screen.queryByText(/You are viewing the Password version/),
    ).toBeNull();
  });

  it("changes who can access a password from the sidebar's Security", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("GET", "/api/v1/passwords/{id}", 200, detail(WIFI));
    const sent: unknown[] = [];
    respondWith("PATCH", "/api/v1/passwords/{id}", (body) => {
      sent.push(body);
      return result(200, detail(WIFI, { access: "private" }));
    });
    renderApp(`/organizations/${ORG}/passwords/${String(WIFI.short_id)}`);
    const sidebar = within(
      await screen.findByRole("complementary", { name: "Password sidebar" }),
    );
    await user.click(sidebar.getByRole("button", { name: "Security" }));
    expect(
      await sidebar.findByRole("radio", {
        name: /All Papyrus users with access to Acme Corp/,
      }),
    ).toBeTruthy();
    await user.click(sidebar.getByRole("radio", { name: /Only me/ }));
    await waitFor(() => {
      expect(sent).toEqual([
        { access: "private", access_user_ids: [], access_group_ids: [] },
      ]);
    });
  });

  it("edits a password without its access, which the sidebar keeps", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond(
      "GET",
      "/api/v1/passwords/{id}",
      200,
      detail(WIFI, { access: "specific" }),
    );
    let sent: Record<string, unknown> | undefined;
    respondWith("PATCH", "/api/v1/passwords/{id}", (body) => {
      sent = body as Record<string, unknown>;
      return result(200, detail(WIFI));
    });
    renderApp(`/organizations/${ORG}/passwords/${String(WIFI.short_id)}/edit`);
    expect(
      await screen.findByRole("heading", { level: 1, name: "Edit Password" }),
    ).toBeTruthy();
    expect(
      screen.queryByRole("complementary", { name: "Security" }),
    ).toBeNull();
    const sidebar = within(
      screen.getByRole("complementary", { name: "Password sidebar" }),
    );
    expect(
      sidebar.getByRole("link", { name: "Edit" }).getAttribute("aria-current"),
    ).toBe("page");
    await user.click(await screen.findByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(sent).toBeDefined();
    });
    expect(sent).not.toHaveProperty("access");
    expect(sent).not.toHaveProperty("access_user_ids");
    // The folder is changed by moving the password in the list.
    expect(screen.queryByRole("textbox", { name: "Folder" })).toBeNull();
    expect(sent).not.toHaveProperty("folder_id");
  });

  it("hides the notes without any, and editing from read-only accounts", async () => {
    signIn(GRACE);
    respond("GET", "/api/v1/passwords/{id}", 200, detail(WIFI));
    renderApp(`/organizations/${ORG}/passwords/${String(WIFI.short_id)}`);
    expect(
      await screen.findByRole("heading", { level: 1, name: /^Guest Wi-Fi/ }),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Notes" })).toBeNull();
    expect(screen.queryByRole("link", { name: "Edit" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Archive" })).toBeNull();
    expect(screen.getByRole("button", { name: "Show Password" })).toBeTruthy();
  });

  it("does not show a password of another organization", async () => {
    signIn(ADA);
    respond(
      "GET",
      "/api/v1/passwords/{id}",
      200,
      detail(WIFI, { organization_id: "0192f0c4-0000-7000-8000-0000000000a9" }),
    );
    renderApp(`/organizations/${ORG}/passwords/${String(WIFI.short_id)}`);
    expect(await screen.findByText(/There is no such password/)).toBeTruthy();
    expect(screen.queryByRole("heading", { name: /Guest Wi-Fi/ })).toBeNull();
  });

  it("deletes a selected folder, keeping its passwords", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let deleted: string | undefined;
    respondWith("DELETE", "/api/v1/password-folders/{id}", (_body, request) => {
      deleted = request.params?.path?.id;
      return result(204);
    });
    renderApp(`/organizations/${ORG}/passwords`);
    const table = within(
      await screen.findByRole("table", { name: "Passwords" }),
    );
    await user.click(
      table.getByRole("checkbox", { name: "Select folder Network" }),
    );
    expect(screen.getByText("1 selected")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Delete Folder" }));
    const dialog = within(
      await screen.findByRole("dialog", { name: "Delete Folder" }),
    );
    expect(dialog.getByText(/The 1 item in it move up one level/)).toBeTruthy();
    await user.click(dialog.getByRole("button", { name: "Delete" }));
    await waitFor(() => {
      expect(deleted).toBe(NETWORK.id);
    });
  });

  it("moves passwords into a folder by dragging them onto it", async () => {
    signIn(ADA);
    const moved: unknown[] = [];
    respondWith("PATCH", "/api/v1/passwords/{id}", (body, request) => {
      moved.push({ id: request.params?.path?.id, ...(body as object) });
      return result(200, detail(WIFI));
    });
    renderApp(`/organizations/${ORG}/passwords`);
    const table = within(
      await screen.findByRole("table", { name: "Passwords" }),
    );
    const wifi = table.getByText("Guest Wi-Fi").closest("tr");
    const folder = table.getByText("Network").closest("tr");
    if (wifi === null || folder === null) throw new Error("rows not found");
    expect(wifi.getAttribute("draggable")).toBe("true");
    const dataTransfer = {
      setData: () => undefined,
      effectAllowed: "",
      dropEffect: "",
    };
    fireEvent.dragStart(wifi, { dataTransfer });
    fireEvent.dragOver(folder, { dataTransfer });
    expect(folder.hasAttribute("data-drop-target")).toBe(true);
    fireEvent.drop(folder, { dataTransfer });
    await waitFor(() => {
      expect(moved).toEqual([{ id: WIFI.id, folder_id: NETWORK.id }]);
    });
  });

  it("nests folders: shows a folder's own, names the path, and moves folders by dragging", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const VPNS = {
      ...NETWORK,
      id: "0192f0c4-0000-7000-8000-0000000000f2",
      short_id: 500000012,
      name: "VPNs",
    };
    const SITE = {
      ...NETWORK,
      id: "0192f0c4-0000-7000-8000-0000000000f3",
      short_id: 500000013,
      parent_id: NETWORK.id,
      name: "Site A",
    };
    respond("GET", "/api/v1/organizations/{id}/passwords", 200, {
      folders: [NETWORK, SITE, VPNS],
      passwords: [ROUTER, WIFI],
      categories: [],
      standard_categories: [],
    });
    const moved: unknown[] = [];
    respondWith("PATCH", "/api/v1/password-folders/{id}", (body, request) => {
      moved.push({ id: request.params?.path?.id, ...(body as object) });
      return result(200, VPNS);
    });
    const created: unknown[] = [];
    respondWith(
      "POST",
      "/api/v1/organizations/{id}/password-folders",
      (body) => {
        created.push(body);
        return result(201, VPNS);
      },
    );
    renderApp(`/organizations/${ORG}/passwords`);
    const table = within(
      await screen.findByRole("table", { name: "Passwords" }),
    );
    // Site A is inside Network: not at the top.
    expect(table.queryByText("Site A")).toBeNull();
    expect(table.getByText("1 Folder, 1 Password")).toBeTruthy();

    // VPNs dragged onto Network goes inside it.
    const vpns = table.getByText("VPNs").closest("tr");
    const network = table.getByText("Network").closest("tr");
    if (vpns === null || network === null) throw new Error("rows not found");
    expect(vpns.getAttribute("draggable")).toBe("true");
    const dataTransfer = {
      setData: () => undefined,
      effectAllowed: "",
      dropEffect: "",
    };
    fireEvent.dragStart(vpns, { dataTransfer });
    // Not onto itself.
    fireEvent.dragOver(vpns, { dataTransfer });
    expect(vpns.hasAttribute("data-drop-target")).toBe(false);
    fireEvent.dragOver(network, { dataTransfer });
    expect(network.hasAttribute("data-drop-target")).toBe(true);
    fireEvent.drop(network, { dataTransfer });
    await waitFor(() => {
      expect(moved).toEqual([{ id: VPNS.id, parent_id: NETWORK.id }]);
    });

    // Inside Network, then Site A: the breadcrumbs name the whole path.
    await user.click(table.getByRole("link", { name: "Network" }));
    await user.click(await screen.findByRole("link", { name: "Site A" }));
    const crumbs = within(
      screen.getByRole("navigation", { name: "Breadcrumb" }),
    );
    expect(await crumbs.findByRole("link", { name: "Site A" })).toBeTruthy();
    expect(crumbs.getByRole("link", { name: "Network" })).toBeTruthy();

    // A new folder here goes inside Site A.
    await user.click(screen.getByRole("button", { name: "New" }));
    await user.click(await screen.findByRole("menuitem", { name: "Folder" }));
    const dialog = within(
      await screen.findByRole("dialog", { name: "New Folder" }),
    );
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "Racks");
    await user.click(dialog.getByRole("button", { name: "Create Folder" }));
    await waitFor(() => {
      expect(created).toEqual([{ name: "Racks", parent_id: SITE.id }]);
    });
  });
});
