// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  cleanup,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, organization, renderApp, signIn } from "../test/render";
import { formatUpdated } from "./DocumentsTable";

vi.mock("../api/client", () => import("../test/apiMock"));
// pdf.js needs a real browser; what it is given is what matters here.
vi.mock("./PdfView", () => ({
  default: ({ data, label }: { data: ArrayBuffer; label: string }) => (
    <div role="document" aria-label={label}>
      {`PDF of ${String(data.byteLength)} bytes`}
    </div>
  ),
}));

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

function doc(id: string, name: string, extra: Record<string, unknown> = {}) {
  return {
    id,
    short_id: 400000000 + Number.parseInt(id.slice(-4), 16),
    organization_id: ACME.id,
    folder_id: null,
    kind: "document",
    name,
    file: null,
    status: null,
    created_by: ADA.id,
    created_by_name: "Ada Lovelace",
    created_at: "2026-08-17T09:46:00Z",
    updated_at: null,
    updated_by: null,
    updated_by_name: null,
    archived_at: null,
    access: "organization",
    published_at: null,
    has_draft: false,
    ...extra,
  };
}

const COMPLETE = {
  id: "0192f0c4-0000-7000-8000-0000000000e1",
  name: "Complete",
  color: "green",
};
const DRAFT = {
  id: "0192f0c4-0000-7000-8000-0000000000e2",
  name: "Draft",
  color: "gray",
};
const SHARES = doc("0192f0c4-0000-7000-8000-0000000000d1", "File Shares", {
  status: COMPLETE,
  updated_at: "2026-09-10T16:55:00Z",
  updated_by: "0192f0c4-0000-7000-8000-0000000000c2",
  updated_by_name: "Grace Hopper",
});
const SUBS = doc("0192f0c4-0000-7000-8000-0000000000d2", "Subscriptions", {
  status: DRAFT,
});
const VLANS = doc("0192f0c4-0000-7000-8000-0000000000d3", "VLANs", {
  folder_id: NETWORK.id,
});
const OLD = doc("0192f0c4-0000-7000-8000-0000000000d4", "Old Runbook", {
  archived_at: "2026-03-01T00:00:00Z",
});

beforeEach(() => {
  resetApi();
  respond("GET", "/api/v1/organizations/{id}", 200, {
    ...ACME,
    primary_location: null,
    password_count: 0,
    document_count: 3,
  });
  respond("GET", "/api/v1/organizations/{id}/documents", 200, {
    folders: [NETWORK],
    documents: [SHARES, OLD, SUBS, VLANS],
    statuses: [COMPLETE, DRAFT],
  });
});

describe("Documents", () => {
  it("lists folders and documents with who changed them, and who owns them", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp(`/organizations/${ORG}/documents`);
    expect(
      await screen.findByRole("heading", { level: 1, name: "Documents" }),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Acme Corp" })).toBeNull();

    const table = within(
      await screen.findByRole("table", { name: "Documents" }),
    );
    expect(table.getByText("1 Document")).toBeTruthy();
    const sidebar = within(screen.getByRole("navigation", { name: "Sidebar" }));
    expect(sidebar.getByRole("link", { name: /^Documents\s*3$/ })).toBeTruthy();

    // Changed: when and by whom. Never changed: when it was made, and no one.
    const shares = within(
      table.getByText("File Shares").closest("tr") ?? document.body,
    );
    expect(
      shares.getByText(formatUpdated("2026-09-10T16:55:00Z")),
    ).toBeTruthy();
    expect(shares.getByText("Grace Hopper")).toBeTruthy();
    expect(shares.getByText("Ada Lovelace")).toBeTruthy();
    const subs = within(
      table.getByText("Subscriptions").closest("tr") ?? document.body,
    );
    expect(subs.getByText(formatUpdated(SUBS.created_at))).toBeTruthy();
    expect(subs.queryByText("Grace Hopper")).toBeNull();
    expect(subs.getByText("Ada Lovelace")).toBeTruthy();

    // In its folder, and archived: neither at the top.
    expect(table.queryByText("VLANs")).toBeNull();
    expect(table.queryByText("Old Runbook")).toBeNull();
    expect(screen.getByText("2 of 4")).toBeTruthy();
    await user.click(
      screen.getByRole("checkbox", { name: "Include Archived" }),
    );
    expect(table.getByText("Old Runbook")).toBeTruthy();
    expect(
      table.getByRole("button", { name: "Restore Old Runbook" }),
    ).toBeTruthy();

    await user.type(
      screen.getByRole("textbox", { name: "Search documents" }),
      "vlan",
    );
    expect(table.getByText("VLANs")).toBeTruthy();
  });

  it("shows each document's status as a dot, sortable from the flag column", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp(`/organizations/${ORG}/documents`);
    const table = within(
      await screen.findByRole("table", { name: "Documents" }),
    );
    expect(table.getByRole("img", { name: "Status: Complete" })).toBeTruthy();
    expect(table.getByRole("img", { name: "Status: Draft" })).toBeTruthy();
    // Sorted by status: folders first, then Complete before Draft.
    await user.click(table.getByRole("button", { name: "Status" }));
    const names = table
      .getAllByRole("row")
      .slice(1)
      .map((r) => r.textContent);
    expect(names[0]).toContain("Network");
    expect(names[1]).toContain("File Shares");
    expect(names[2]).toContain("Subscriptions");
  });

  it("names the open folder in the breadcrumb bar, not the heading", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    renderApp(
      `/organizations/${ORG}/documents?folder=${String(NETWORK.short_id)}`,
    );
    const crumbs = within(
      await screen.findByRole("navigation", { name: "Breadcrumb" }),
    );
    const folder = await crumbs.findByRole("link", { name: "Network" });
    expect(folder.getAttribute("aria-current")).toBe("page");
    expect(
      crumbs
        .getByRole("link", { name: "Documents" })
        .getAttribute("aria-current"),
    ).toBeNull();
    expect(
      screen.getByRole("heading", { level: 1, name: "Documents" }),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: /Network/ })).toBeNull();
    expect(await screen.findByText("VLANs")).toBeTruthy();

    // Back to the top level from the crumb: no folder crumb.
    await user.click(crumbs.getByRole("link", { name: "Documents" }));
    expect(await screen.findByText("Subscriptions")).toBeTruthy();
    expect(crumbs.queryByRole("link", { name: "Network" })).toBeNull();
    expect(
      crumbs
        .getByRole("link", { name: "Documents" })
        .getAttribute("aria-current"),
    ).toBe("page");
  });

  it("creates an untitled document from New and opens it in the editor", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const WRITTEN = doc(
      "0192f0c4-0000-7000-8000-0000000000da",
      "Untitled Document",
      {
        kind: "document",
      },
    );
    const created: unknown[] = [];
    respondWith("POST", "/api/v1/organizations/{id}/documents", (body) => {
      created.push(body);
      return result(201, WRITTEN);
    });
    respond("GET", "/api/v1/documents/{id}", 200, WRITTEN);
    respond("GET", "/api/v1/documents/{id}/content", 200, {
      content: "",
      published_at: null,
      published_by_name: null,
      version: 0,
      draft: null,
      draft_saved_at: null,
      draft_saved_by_name: null,
      editable: true,
    });
    renderApp(`/organizations/${ORG}/documents`);
    await user.click(
      await screen.findByRole("button", { name: "New" }, { timeout: 5000 }),
    );
    await user.click(await screen.findByRole("menuitem", { name: "Document" }));
    await waitFor(() => {
      expect(created).toEqual([
        { name: "Untitled Document", kind: "document", folder_id: null },
      ]);
    });
    expect(
      await screen.findByRole("button", { name: "Publish" }, { timeout: 5000 }),
    ).toBeTruthy();
  });

  it("creates an untitled canvas from New, opens it, and renames it from its title", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const CANVAS = doc(
      "0192f0c4-0000-7000-8000-0000000000d9",
      "Untitled Canvas",
      {
        kind: "canvas",
        folder_id: NETWORK.id,
      },
    );
    const created: unknown[] = [];
    respondWith("POST", "/api/v1/organizations/{id}/documents", (body) => {
      created.push(body);
      return result(201, CANVAS);
    });
    let current = CANVAS;
    respondWith("GET", "/api/v1/documents/{id}", () => result(200, current));
    respond("GET", "/api/v1/documents/{id}/canvas", 200, {
      nodes: [],
      editable: true,
    });
    const renamed: unknown[] = [];
    respondWith("PATCH", "/api/v1/documents/{id}", (body) => {
      renamed.push(body);
      current = { ...CANVAS, name: "Network Map" };
      return result(200, current);
    });
    renderApp(
      `/organizations/${ORG}/documents?folder=${String(NETWORK.short_id)}`,
    );
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.click(await screen.findByRole("menuitem", { name: "Canvas" }));
    await waitFor(() => {
      expect(created).toEqual([
        { name: "Untitled Canvas", kind: "canvas", folder_id: NETWORK.id },
      ]);
    });

    // The canvas fills the page, its title top left. It loads apart, which
    // takes longer than a second when every test file runs at once.
    expect(
      await screen.findByRole(
        "application",
        { name: "Untitled Canvas" },
        { timeout: 5000 },
      ),
    ).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
    // The breadcrumbs name the folder it is in, before it.
    const crumbs = within(
      screen.getByRole("navigation", { name: "Breadcrumb" }),
    );
    expect(
      await crumbs.findByRole("link", { name: "Untitled Canvas" }),
    ).toBeTruthy();
    const trail = crumbs.getAllByRole("link").map((l) => l.textContent);
    expect(trail.slice(-3)).toEqual([
      "Documents",
      "Network",
      "Untitled Canvas",
    ]);

    // Renaming is part of editing.
    expect(
      screen.queryByRole("button", { name: "Rename Untitled Canvas" }),
    ).toBeNull();
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await user.click(
      screen.getByRole("button", { name: "Rename Untitled Canvas" }),
    );
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Network Map{Enter}");
    await waitFor(() => {
      expect(renamed).toEqual([{ name: "Network Map" }]);
    });
    expect(
      await screen.findByRole("heading", { level: 1, name: "Network Map" }),
    ).toBeTruthy();

    // Zooming with Ctrl+scroll, and back to 100%.
    const surface = screen.getByRole("application");
    fireEvent.wheel(surface, { deltaY: -100, ctrlKey: true });
    expect(screen.queryByRole("button", { name: /^Zoom 100%/ })).toBeNull();
    await user.click(
      screen.getByRole("button", { name: /^Zoom \d+%, back to 100%$/ }),
    );
    expect(screen.getByRole("button", { name: /^Zoom 100%/ })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(screen.getByRole("button", { name: "Edit" })).toBeTruthy();
  });

  it("opens a canvas where it was left, and archives it back to its folder", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const CANVAS = doc("0192f0c4-0000-7000-8000-0000000000d9", "Network Map", {
      kind: "canvas",
      folder_id: NETWORK.id,
    });
    localStorage.setItem(
      `papyrus.canvas.${CANVAS.id}.view`,
      JSON.stringify({ x: 10, y: 20, zoom: 2 }),
    );
    respond("GET", "/api/v1/documents/{id}", 200, CANVAS);
    let archived: string | undefined;
    respondWith("POST", "/api/v1/documents/{id}/archive", (_body, request) => {
      archived = request.params?.path?.id;
      return result(200, { ...CANVAS, archived_at: "2026-12-01T00:00:00Z" });
    });
    renderApp(`/organizations/${ORG}/documents/${String(CANVAS.short_id)}`);
    expect(
      await screen.findByRole("button", { name: /^Zoom 200%/ }),
    ).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Archive" }));
    const dialog = within(
      await screen.findByRole("dialog", { name: "Archive Document" }),
    );
    await user.click(dialog.getByRole("button", { name: "Archive" }));
    await waitFor(() => {
      expect(archived).toBe(CANVAS.id);
    });
    // Back in Network's list.
    expect(
      await screen.findByRole("table", { name: "Documents" }),
    ).toBeTruthy();
    expect(await screen.findByText("VLANs")).toBeTruthy();
  });

  it("offers Document, Folder, File Upload and Canvas under New", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const sent: unknown[] = [];
    respondWith(
      "POST",
      "/api/v1/organizations/{id}/document-folders",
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
    renderApp(`/organizations/${ORG}/documents`);
    await user.click(await screen.findByRole("button", { name: "New" }));
    for (const name of ["Document", "Folder", "File Upload", "Canvas"]) {
      expect(await screen.findByRole("menuitem", { name })).toBeTruthy();
    }
    await user.click(screen.getByRole("menuitem", { name: "Folder" }));
    const dialog = within(
      await screen.findByRole("dialog", { name: "New Folder" }),
    );
    await user.type(dialog.getByRole("textbox", { name: "Name" }), "Servers");
    await user.click(dialog.getByRole("button", { name: "Create Folder" }));
    await waitFor(() => {
      expect(sent).toEqual([{ name: "Servers", parent_id: null }]);
    });
  });

  it("archives a document and deletes a folder, keeping its documents", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let archived: string | undefined;
    let deleted: string | undefined;
    respondWith("POST", "/api/v1/documents/{id}/archive", (_body, request) => {
      archived = request.params?.path?.id;
      return result(200, SUBS);
    });
    respondWith("DELETE", "/api/v1/document-folders/{id}", (_body, request) => {
      deleted = request.params?.path?.id;
      return result(204);
    });
    renderApp(`/organizations/${ORG}/documents`);
    const table = within(
      await screen.findByRole("table", { name: "Documents" }),
    );
    await user.click(
      table.getByRole("button", { name: "Archive Subscriptions" }),
    );
    const archive = within(
      await screen.findByRole("dialog", { name: "Archive Document" }),
    );
    await user.click(archive.getByRole("button", { name: "Archive" }));
    await waitFor(() => {
      expect(archived).toBe(SUBS.id);
    });

    await user.click(
      table.getByRole("button", { name: "Delete folder Network" }),
    );
    const dialog = within(
      await screen.findByRole("dialog", { name: "Delete Folder" }),
    );
    expect(dialog.getByText(/The 1 item in it move up one level/)).toBeTruthy();
    await user.click(dialog.getByRole("button", { name: "Delete" }));
    await waitFor(() => {
      expect(deleted).toBe(NETWORK.id);
    });
  });

  it("moves documents into a folder by dragging them onto it", async () => {
    signIn(ADA);
    const moved: unknown[] = [];
    respondWith("PATCH", "/api/v1/documents/{id}", (body, request) => {
      moved.push({ id: request.params?.path?.id, ...(body as object) });
      return result(200, SUBS);
    });
    renderApp(`/organizations/${ORG}/documents`);
    const table = within(
      await screen.findByRole("table", { name: "Documents" }),
    );
    const subs = table.getByText("Subscriptions").closest("tr");
    const folder = table.getByText("Network").closest("tr");
    if (subs === null || folder === null) throw new Error("rows not found");
    expect(subs.getAttribute("draggable")).toBe("true");
    const dataTransfer = {
      setData: () => undefined,
      effectAllowed: "",
      dropEffect: "",
    };
    fireEvent.dragStart(subs, { dataTransfer });
    fireEvent.dragOver(folder, { dataTransfer });
    expect(folder.hasAttribute("data-drop-target")).toBe(true);
    fireEvent.drop(folder, { dataTransfer });
    await waitFor(() => {
      expect(moved).toEqual([{ id: SUBS.id, folder_id: NETWORK.id }]);
    });
  });

  it("uploads a text file into the open folder and shows it as it is", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const NOTES = doc("0192f0c4-0000-7000-8000-0000000000da", "notes", {
      kind: "file",
      folder_id: NETWORK.id,
      file: {
        file_type: "text",
        name: "notes.txt",
        size: 14,
        url: "/api/v1/documents/0192f0c4-0000-7000-8000-0000000000da/file",
      },
    });
    let query: unknown;
    let sentBody: unknown;
    respondWith(
      "POST",
      "/api/v1/organizations/{id}/documents/upload",
      (body, request) => {
        query = request.params?.query;
        sentBody = body;
        return result(201, NOTES);
      },
    );
    respond("GET", "/api/v1/documents/{id}", 200, NOTES);
    respond(
      "GET",
      "/api/v1/documents/{id}/file",
      200,
      new TextEncoder().encode("hello\n  <b>world").buffer,
    );
    renderApp(
      `/organizations/${ORG}/documents?folder=${String(NETWORK.short_id)}`,
    );
    await user.click(await screen.findByRole("button", { name: "New" }));
    await user.click(
      await screen.findByRole("menuitem", { name: "File Upload" }),
    );
    const file = new File(["hello\n  <b>world"], "notes.txt", {
      type: "text/plain",
    });
    const picker = screen.getByLabelText<HTMLInputElement>("File to upload");
    expect(picker.accept).toContain(".pdf");
    fireEvent.change(picker, { target: { files: [file] } });
    await waitFor(() => {
      expect(query).toEqual({ name: "notes.txt", folder_id: NETWORK.id });
    });
    expect(sentBody).toBe(file);
    // It stays on the list.
    expect(screen.getByRole("table", { name: "Documents" })).toBeTruthy();
    expect(screen.queryByLabelText("notes")).toBeNull();
  });

  it("shows a text file as it is", async () => {
    signIn(ADA);
    const NOTES = doc("0192f0c4-0000-7000-8000-0000000000da", "notes", {
      kind: "file",
      file: {
        file_type: "text",
        name: "notes.txt",
        size: 14,
        url: "/api/v1/documents/0192f0c4-0000-7000-8000-0000000000da/file",
      },
    });
    respond("GET", "/api/v1/documents/{id}", 200, NOTES);
    respond(
      "GET",
      "/api/v1/documents/{id}/file",
      200,
      new TextEncoder().encode("hello\n  <b>world").buffer,
    );
    renderApp(`/organizations/${ORG}/documents/${String(NOTES.short_id)}`);

    // Its lines as written, as text rather than markup.
    const text = await screen.findByLabelText("notes");
    expect(text.textContent).toBe("hello\n  <b>world");
    expect(text.querySelector("b")).toBeNull();
    const download = screen.getByRole("link", { name: "Download" });
    expect(download.getAttribute("href")).toBe(
      `/api/v1/documents/${NOTES.id}/file`,
    );
    expect(download.getAttribute("download")).toBe("notes.txt");
    // Shown as it is: nothing to edit.
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    expect(screen.getByRole("button", { name: "Archive" })).toBeTruthy();
  });

  it("shows a PDF in the page, and has no Edit for it", async () => {
    signIn(ADA);
    const MANUAL = doc(
      "0192f0c4-0000-7000-8000-0000000000db",
      "Switch Manual",
      {
        kind: "file",
        file: {
          file_type: "pdf",
          name: "Switch Manual.pdf",
          size: 4,
          url: "/api/v1/documents/0192f0c4-0000-7000-8000-0000000000db/file",
        },
      },
    );
    respond("GET", "/api/v1/organizations/{id}/documents", 200, {
      folders: [NETWORK],
      documents: [MANUAL, SUBS],
      statuses: [COMPLETE, DRAFT],
    });
    // Listed without an Edit button, unlike other documents.
    renderApp(`/organizations/${ORG}/documents`);
    expect(
      await screen.findByRole("link", { name: "Switch Manual" }),
    ).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Edit Switch Manual" }),
    ).toBeNull();
    // Written text has an Edit that opens its editor.
    expect(
      screen
        .getByRole("link", { name: "Edit Subscriptions" })
        .getAttribute("href"),
    ).toContain("mode=edit");
    cleanup();

    respond("GET", "/api/v1/documents/{id}", 200, MANUAL);
    respond(
      "GET",
      "/api/v1/documents/{id}/file",
      200,
      new Uint8Array([37, 80, 68, 70]).buffer,
    );
    renderApp(`/organizations/${ORG}/documents/${String(MANUAL.short_id)}`);
    const pdf = await screen.findByRole("document", { name: "Switch Manual" });
    expect(pdf.textContent).toBe("PDF of 4 bytes");
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    expect(screen.getByRole("button", { name: "Archive" })).toBeTruthy();
  });
});
