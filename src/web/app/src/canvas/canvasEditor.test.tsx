// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  act,
  fireEvent,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, respondWith, resetApi, result } from "../test/apiMock";
import { ADA, organization, renderApp, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp");
const CANVAS = {
  id: "0192f0c4-0000-7000-8000-0000000000d9",
  short_id: 400000009,
  organization_id: ACME.id,
  folder_id: null,
  kind: "canvas",
  name: "Network Map",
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
};

interface Saved {
  nodes: {
    id: string;
    kind: string;
    text?: string;
    shape?: string;
    color?: string;
    collapsed?: boolean;
    x: number;
    y: number;
  }[];
}

let saved: Saved[] = [];

beforeEach(() => {
  resetApi();
  signIn(ADA);
  saved = [];
  respond("GET", "/api/v1/organizations/{id}", 200, {
    ...ACME,
    primary_location: null,
    password_count: 0,
    document_count: 1,
  });
  respond("GET", "/api/v1/documents/{id}", 200, CANVAS);
  respond("GET", "/api/v1/documents/{id}/canvas", 200, {
    nodes: [],
    editable: true,
  });
  respondWith("PUT", "/api/v1/documents/{id}/canvas", (body) => {
    saved.push(body as Saved);
    return result(200, { ...(body as object), editable: true });
  });
});

const last = () => saved.at(-1)?.nodes ?? [];

describe("Canvas editing", () => {
  it("adds cards from the right-click menu, types Markdown into them, and styles them", async () => {
    const user = userEvent.setup();
    renderApp(
      `/organizations/${String(ACME.short_id)}/documents/${String(CANVAS.short_id)}`,
    );
    await user.click(
      await screen.findByRole("button", { name: "Edit" }, { timeout: 5000 }),
    );

    const surface = screen.getByRole("application", { name: "Network Map" });
    fireEvent.pointerDown(surface, {
      button: 2,
      pointerId: 1,
      clientX: 100,
      clientY: 100,
    });
    fireEvent.pointerUp(surface, {
      button: 2,
      pointerId: 1,
      clientX: 100,
      clientY: 100,
    });
    const menu = within(await screen.findByRole("menu"));
    expect(menu.getAllByRole("menuitem").map((i) => i.textContent)).toEqual([
      "Add Card",
      "Add Media",
      "Create Group",
      "Undo",
      "Paste",
      "Snap to Grid",
      "Snap to Objects",
    ]);
    // Undo has nothing to take back yet; both snaps are on.
    expect(
      menu.getByRole("menuitem", { name: "Undo" }).hasAttribute("disabled") ||
        menu
          .getByRole("menuitem", { name: "Undo" })
          .getAttribute("data-disabled") === "true",
    ).toBe(true);
    for (const name of ["Snap to Grid", "Snap to Objects"]) {
      expect(
        menu.getByRole("menuitem", { name }).getAttribute("aria-checked"),
      ).toBe("true");
    }

    await user.click(menu.getByRole("menuitem", { name: "Add Card" }));
    const text = await screen.findByRole("textbox", {
      name: "Card text, in Markdown",
    });
    await user.type(text, "**Core** switch");
    act(() => {
      text.blur();
    });
    const card = await screen.findByRole("group", {
      name: /^Card \*\*Core\*\* switch/,
    });
    expect(within(card).getByText("Core").tagName).toBe("STRONG");
    // Selected: grips on its four sides and corners, and the toolbar above it.
    expect(card.querySelectorAll("[data-handle]")).toHaveLength(8);
    const toolbar = within(screen.getByRole("toolbar", { name: "Selection" }));
    expect(
      toolbar.getAllByRole("button").map((b) => b.getAttribute("aria-label")),
    ).toEqual([
      "Delete",
      "Color",
      "Zoom to selection",
      "Edit",
      "Text align",
      "Shape",
      "Outline",
    ]);

    // The palette: gray, then the six colours, then any colour.
    await user.click(toolbar.getByRole("button", { name: "Color" }));
    const palette = within(
      await screen.findByRole("dialog", { name: "Color" }),
    );
    expect(
      palette.getAllByRole("button").map((b) => b.getAttribute("aria-label")),
    ).toEqual([
      "Default color",
      "Red",
      "Orange",
      "Yellow",
      "Green",
      "Cyan",
      "Purple",
      "Custom color",
    ]);
    await user.click(palette.getByRole("button", { name: "Purple" }));
    await waitFor(
      () => {
        expect(last()[0]?.color).toBe("purple");
      },
      { timeout: 3000 },
    );
    await user.click(toolbar.getByRole("button", { name: "Color" }));
    await user.click(
      await screen.findByRole("button", { name: "Custom color" }),
    );
    const picker = within(
      await screen.findByRole("dialog", { name: "Custom color" }),
    );
    expect(picker.getByRole("slider", { name: "Hue" })).toBeTruthy();
    const red = picker.getByRole("textbox", { name: "Red" });
    await user.clear(red);
    await user.type(red, "255");
    await waitFor(
      () => {
        expect(last()[0]?.color).toBe("#ff0000");
      },
      { timeout: 3000 },
    );
    await user.keyboard("{Escape}");

    await user.click(toolbar.getByRole("button", { name: "Shape" }));
    await user.click(await screen.findByRole("button", { name: "Decision" }));
    await waitFor(
      () => {
        expect(last()).toEqual([
          expect.objectContaining({
            kind: "card",
            text: "**Core** switch",
            shape: "diamond",
          }),
        ]);
      },
      { timeout: 3000 },
    );

    // Edit types into it again.
    await user.click(toolbar.getByRole("button", { name: "Edit" }));
    expect(
      await screen.findByRole("textbox", { name: "Card text, in Markdown" }),
    ).toBeTruthy();
    act(() => {
      screen.getByRole("textbox", { name: "Card text, in Markdown" }).blur();
    });

    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(screen.queryByRole("group", { name: /^Card/ })).toBeNull();
    await waitFor(
      () => {
        expect(last()).toEqual([]);
      },
      { timeout: 3000 },
    );
  }, 20000);

  it("only shows what the canvas holds until Edit", async () => {
    respond("GET", "/api/v1/documents/{id}/canvas", 200, {
      nodes: [
        {
          id: "a",
          kind: "card",
          x: 0,
          y: 0,
          width: 200,
          height: 60,
          text: "Router",
        },
      ],
      editable: true,
    });
    renderApp(
      `/organizations/${String(ACME.short_id)}/documents/${String(CANVAS.short_id)}`,
    );
    const card = await screen.findByRole(
      "group",
      { name: "Card Router" },
      { timeout: 5000 },
    );
    expect(within(card).getByText("Router")).toBeTruthy();
    const surface = screen.getByRole("application", { name: "Network Map" });
    fireEvent.pointerDown(surface, {
      button: 2,
      pointerId: 1,
      clientX: 100,
      clientY: 100,
    });
    fireEvent.pointerUp(surface, {
      button: 2,
      pointerId: 1,
      clientX: 100,
      clientY: 100,
    });
    expect(screen.queryByRole("menu")).toBeNull();
    fireEvent.pointerDown(card, { button: 0, pointerId: 2 });
    expect(screen.queryByRole("toolbar", { name: "Selection" })).toBeNull();
  });

  it("folds groups, lays out what they hold, and selects as the box is dragged", async () => {
    const user = userEvent.setup();
    respond("GET", "/api/v1/documents/{id}/canvas", 200, {
      nodes: [
        {
          id: "g",
          kind: "group",
          x: 0,
          y: 0,
          width: 600,
          height: 400,
          text: "Rack",
        },
        {
          id: "a",
          kind: "card",
          x: 40,
          y: 40,
          width: 200,
          height: 60,
          text: "Router",
        },
        {
          id: "b",
          kind: "card",
          x: 300,
          y: 200,
          width: 200,
          height: 60,
          text: "Switch",
        },
      ],
      editable: true,
    });
    renderApp(
      `/organizations/${String(ACME.short_id)}/documents/${String(CANVAS.short_id)}`,
    );
    expect(
      await screen.findByRole(
        "group",
        { name: "Card Router" },
        { timeout: 5000 },
      ),
    ).toBeTruthy();
    // Reading, a group still folds, but nothing is saved.
    await user.click(screen.getByRole("button", { name: "Collapse group" }));
    expect(screen.queryByRole("group", { name: "Card Router" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Expand group" }));
    expect(screen.getByRole("group", { name: "Card Router" })).toBeTruthy();

    await user.click(await screen.findByRole("button", { name: "Edit" }));
    // The box selects what it touches while it is still being dragged.
    const surface = screen.getByRole("application", { name: "Network Map" });
    fireEvent.pointerDown(surface, {
      button: 0,
      pointerId: 3,
      clientX: 650,
      clientY: 30,
    });
    fireEvent.pointerMove(surface, {
      button: 0,
      pointerId: 3,
      clientX: 230,
      clientY: 230,
    });
    expect(
      screen
        .getByRole("group", { name: "Card Router" })
        .getAttribute("aria-selected"),
    ).toBe("true");
    expect(
      screen
        .getByRole("group", { name: "Card Switch" })
        .getAttribute("aria-selected"),
    ).toBe("true");
    fireEvent.pointerUp(surface, {
      button: 0,
      pointerId: 3,
      clientX: 230,
      clientY: 230,
    });

    // The group alone: Arrange lays out what it holds.
    await user.keyboard("{Escape}");
    fireEvent.pointerDown(screen.getByRole("group", { name: "Group Rack" }), {
      button: 0,
      pointerId: 4,
    });
    fireEvent.pointerUp(screen.getByRole("group", { name: "Group Rack" }), {
      button: 0,
      pointerId: 4,
    });
    const toolbar = within(screen.getByRole("toolbar", { name: "Selection" }));
    await user.click(toolbar.getByRole("button", { name: "Arrange" }));
    const arrange = within(await screen.findByRole("menu"));
    expect(arrange.getAllByRole("menuitem").map((i) => i.textContent)).toEqual([
      "Align left",
      "Align center",
      "Align right",
      "Align top",
      "Align middle",
      "Align bottom",
      "Arrange in a row",
      "Arrange in a column",
      "Arrange in a grid",
      "Distribute horizontal spacing",
      "Distribute vertical spacing",
      "Justify horizontally",
      "Justify vertically",
    ]);
    await user.click(
      arrange.getByRole("menuitem", { name: "Arrange in a row" }),
    );
    await waitFor(
      () => {
        const at = Object.fromEntries(last().map((n) => [n.id, [n.x, n.y]]));
        // Side by side, 20 apart, and the group fitted round them.
        expect(at).toEqual({ g: [0, 0], a: [40, 40], b: [260, 40] });
      },
      { timeout: 3000 },
    );

    // Folding while editing is saved with the canvas.
    await user.click(screen.getByRole("button", { name: "Collapse group" }));
    expect(screen.queryByRole("group", { name: "Card Switch" })).toBeNull();
    await waitFor(
      () => {
        expect(last().find((n) => n.id === "g")?.collapsed).toBe(true);
      },
      { timeout: 3000 },
    );
  }, 20000);
});
