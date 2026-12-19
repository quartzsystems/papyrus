// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, GRACE, organization, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp");
const ORG = String(ACME.short_id);

const RUNBOOK = {
  id: "0192f0c4-0000-7000-8000-0000000000d1",
  short_id: 400000001,
  organization_id: ACME.id,
  folder_id: null,
  kind: "document",
  name: "Restore Runbook",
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
  published_at: "2026-09-01T10:00:00Z",
  has_draft: false,
};

const PUBLISHED = {
  content: "## Steps\n\nPress <kbd>F8</kbd>.\n\n> [!WARNING]\n> Takes hours.\n",
  published_at: "2026-09-01T10:00:00Z",
  published_by_name: "Ada Lovelace",
  version: 1,
  draft: null,
  draft_saved_at: null,
  draft_saved_by_name: null,
  editable: true,
};

const FIREWALL = {
  id: "0192f0c4-0000-7000-8000-0000000000b1",
  short_id: 300000001,
  name: "Firewall admin",
  username: "admin",
  url: "",
  category: "Network",
  has_password: true,
  has_otp: false,
  archived: false,
};

beforeEach(() => {
  resetApi();
  window.localStorage.clear();
  respond("GET", "/api/v1/organizations/{id}", 200, {
    ...ACME,
    primary_location: null,
    password_count: 1,
    document_count: 1,
  });
  respond("GET", "/api/v1/documents/{id}", 200, RUNBOOK);
  respond("GET", "/api/v1/documents/{id}/content", 200, PUBLISHED);
  respond("GET", "/api/v1/documents/{id}/attachments", 200, []);
  respond("GET", "/api/v1/documents/{id}/related-items", 200, []);
  respond("GET", "/api/v1/documents/{id}/passwords", 200, [FIREWALL]);
  respond("GET", "/api/v1/documents/{id}/revisions", 200, [
    {
      version: 1,
      name: "Restore Runbook",
      created_at: PUBLISHED.published_at,
      created_by_name: "Ada Lovelace",
    },
  ]);
  respond("GET", "/api/v1/documents/{id}/access", 200, {
    access: "organization",
    access_user_ids: [],
    access_group_ids: [],
  });
});

const page = `/organizations/${ORG}/documents/${String(RUNBOOK.short_id)}`;

describe("Written documents", () => {
  it("read as published, with the passwords they show", async () => {
    signIn(GRACE);
    const user = userEvent.setup();
    respond("GET", "/api/v1/documents/{id}/content", 200, {
      ...PUBLISHED,
      editable: false,
    });
    respondWith("POST", "/api/v1/passwords/{id}/reveal", () =>
      result(200, { password: "s3cret!" }),
    );
    renderApp(page);

    const body = await screen.findByRole(
      "document",
      { name: "Restore Runbook" },
      { timeout: 5000 },
    );
    expect(
      within(body).getByRole("heading", { level: 2, name: "Steps" }),
    ).toBeTruthy();
    expect(body.querySelector("kbd")?.textContent).toBe("F8");
    expect(within(body).getByText("Warning")).toBeTruthy();
    expect(screen.getByText(/^Published .* by Ada Lovelace$/)).toBeTruthy();
    // Readers cannot edit.
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    expect(screen.queryByRole("link", { name: "Edit" })).toBeNull();

    const aside = within(screen.getByRole("complementary"));
    expect(
      aside.getByRole("heading", { name: "Embedded Passwords" }),
    ).toBeTruthy();
    expect(aside.getByRole("link", { name: "Firewall admin" })).toBeTruthy();
    expect(aside.getByText("admin")).toBeTruthy();
    expect(aside.queryByRole("link", { name: "New Password" })).toBeNull();
    await user.click(
      aside.getByRole("button", { name: "Reveal Firewall admin" }),
    );
    expect(await aside.findByText("s3cret!")).toBeTruthy();
  });

  it("edits a draft that saves itself, previews it and publishes it", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    let content: Record<string, unknown> = PUBLISHED;
    const drafts: unknown[] = [];
    respondWith("GET", "/api/v1/documents/{id}/content", () =>
      result(200, content),
    );
    respondWith("PUT", "/api/v1/documents/{id}/draft", (body) => {
      drafts.push(body);
      const draft = (body as { content: string }).content;
      content = {
        ...content,
        draft,
        draft_saved_at: "2026-12-19T12:04:00Z",
        draft_saved_by_name: "Ada",
      };
      return result(200, content);
    });
    let published = 0;
    respondWith("POST", "/api/v1/documents/{id}/publish", () => {
      published += 1;
      content = { ...content, content: content.draft, draft: null, version: 2 };
      return result(200, content);
    });
    renderApp(`${page}?mode=edit`);

    expect(
      await screen.findByRole(
        "tab",
        { name: "Edit", selected: true },
        { timeout: 5000 },
      ),
    ).toBeTruthy();
    expect(screen.getByRole("toolbar", { name: "Formatting" })).toBeTruthy();
    expect(
      screen.getByText(
        "Saved as Markdown. HTML is allowed and cleaned on save.",
      ),
    ).toBeTruthy();
    expect(
      screen.getByRole("textbox", { name: "Document title" }),
    ).toBeTruthy();
    // Rich is the default; Split shows the source beside the preview.
    expect(
      screen.getByRole("radio", { name: "Rich", checked: true }),
    ).toBeTruthy();
    await user.click(screen.getByRole("radio", { name: "Split" }));
    const preview = await screen.findByLabelText("Split preview");
    expect(
      within(preview).getByRole("heading", { name: "Steps" }),
    ).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Callout" }));
    expect(await screen.findByText("Unsaved changes")).toBeTruthy();
    await waitFor(
      () => {
        expect(drafts).toHaveLength(1);
      },
      { timeout: 4000 },
    );
    expect((drafts[0] as { content: string }).content).toContain(
      "> [!NOTE]\n> Text",
    );
    expect(await screen.findByText(/^Draft saved/)).toBeTruthy();
    expect(within(preview).getByText("Note")).toBeTruthy();

    await user.click(screen.getByRole("tab", { name: "Preview" }));
    expect(
      await screen.findByRole("tab", { name: "Preview", selected: true }),
    ).toBeTruthy();
    expect(screen.getByRole("document", { name: "Preview" })).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Publish" }));
    await waitFor(() => {
      expect(published).toBe(1);
    });
    // Back to reading what is now published.
    const body = await screen.findByRole(
      "document",
      { name: "Restore Runbook" },
      { timeout: 5000 },
    );
    expect(within(body).getByText("Note")).toBeTruthy();
  }, 15000);

  it("makes embedded passwords from the sidebar, and comes back to the document", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    respond("GET", "/api/v1/organizations/{id}/passwords", 200, {
      folders: [],
      passwords: [],
      categories: [],
      standard_categories: [],
    });
    respond("GET", "/api/v1/organizations/{id}/password-access", 200, {
      users: [],
      groups: [],
    });
    respond("GET", "/api/v1/passwords/{id}/attachments", 200, []);
    respond("GET", "/api/v1/passwords/{id}/related-items", 200, []);
    const created: unknown[] = [];
    respondWith("POST", "/api/v1/organizations/{id}/passwords", (body) => {
      created.push(body);
      return result(201, {
        ...FIREWALL,
        id: "0192f0c4-0000-7000-8000-0000000000b2",
        short_id: 300000002,
        name: "Console",
        organization_id: ACME.id,
        folder_id: null,
        type: "embedded",
        document_id: RUNBOOK.id,
        strength: 2,
        password_changed_at: null,
        created_at: "2026-12-19T12:00:00Z",
        updated_at: "2026-12-19T12:00:00Z",
        archived_at: null,
        notes: "",
        folder_name: null,
        folder_short_id: null,
        access: "organization",
        access_user_ids: [],
        access_group_ids: [],
        created_by: ADA.id,
      });
    });
    renderApp(page);

    const aside = within(
      await screen.findByRole("complementary", {}, { timeout: 5000 }),
    );
    await user.click(await aside.findByRole("link", { name: "New Password" }));
    expect(
      await screen.findByRole("heading", {
        level: 1,
        name: "Create Embedded Password",
      }),
    ).toBeTruthy();
    expect(
      await screen.findByRole("link", { name: "Restore Runbook" }),
    ).toBeTruthy();
    await user.type(screen.getByRole("textbox", { name: "Name" }), "Console");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => {
      expect(created).toEqual([
        expect.objectContaining({
          name: "Console",
          document_id: RUNBOOK.id,
          folder_id: null,
        }),
      ]);
    });
    expect(
      await screen.findByRole(
        "document",
        { name: "Restore Runbook" },
        { timeout: 5000 },
      ),
    ).toBeTruthy();
  }, 15000);

  it("edits in the rich view, keeping what it cannot show as written", async () => {
    signIn(ADA);
    const user = userEvent.setup();
    const drafts: string[] = [];
    respondWith("PUT", "/api/v1/documents/{id}/draft", (body) => {
      const draft = (body as { content: string }).content;
      drafts.push(draft);
      return result(200, {
        ...PUBLISHED,
        draft,
        draft_saved_at: "2026-12-19T12:04:00Z",
      });
    });
    renderApp(`${page}?mode=edit`);

    const rich = await screen.findByRole(
      "textbox",
      { name: "Rich text" },
      { timeout: 5000 },
    );
    expect(
      within(rich).getByRole("heading", { level: 2, name: "Steps" }),
    ).toBeTruthy();
    expect(rich.querySelector("kbd")?.textContent).toBe("F8");
    // The callout is kept raw: shown as it reads, edited in Markdown.
    expect(within(rich).getByText("Markdown and HTML")).toBeTruthy();
    expect(within(rich).getByText("Warning")).toBeTruthy();
    expect(screen.queryByText(/^Line \d+/)).toBeNull();

    await user.click(screen.getByRole("button", { name: "Divider" }));
    await waitFor(
      () => {
        expect(drafts).toHaveLength(1);
      },
      { timeout: 4000 },
    );
    const draft = drafts[0] ?? "";
    expect(draft).toContain("---");
    expect(draft).toContain("## Steps\n\nPress <kbd>F8</kbd>.");
    expect(draft).toContain("> [!WARNING]\n> Takes hours.");

    // Back to the Markdown, which shows the same text.
    await user.click(screen.getByRole("button", { name: "Edit in Markdown" }));
    expect(await screen.findByLabelText("Split preview")).toBeTruthy();
    expect(screen.getByRole("textbox", { name: "Markdown" })).toBeTruthy();
  }, 15000);
});
