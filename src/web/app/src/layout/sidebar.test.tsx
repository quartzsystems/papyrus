// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respond, resetApi } from "../test/apiMock";
import { ADA, organization, renderApp, signIn } from "../test/render";
import { resizedSidebar, SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_MAX_WIDTH, SIDEBAR_WIDTH } from "./sidebarState";

vi.mock("../api/client", () => import("../test/apiMock"));

const ACME = organization("0192f0c4-0000-7000-8000-0000000000a1", "Acme Corp");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  signIn(ADA);
  respond("GET", "/api/v1/organizations/{id}", 200, {
    ...ACME,
    primary_location: null,
    password_count: 3,
  });
});

async function sidebar() {
  renderApp(`/organizations/${String(ACME.short_id)}`);
  return within(await screen.findByRole("navigation", { name: "Sidebar" }));
}

describe("Sidebar", () => {
  it("collapses to icons, with rules for its sections, and back", async () => {
    const user = userEvent.setup();
    const nav = await sidebar();
    expect(nav.getByText("Vendors / Support")).toBeTruthy();
    expect(nav.getByRole("button", { name: "Primary" })).toBeTruthy();

    await user.click(nav.getByRole("button", { name: "Collapse sidebar" }));
    // Names move to the links' labels (and tooltips); counts and titles go.
    expect(nav.queryByText("Vendors / Support")).toBeNull();
    expect(nav.getByRole("link", { name: "Vendors / Support" })).toBeTruthy();
    expect(nav.queryByRole("button", { name: "Primary" })).toBeNull();
    expect(nav.getByRole("separator", { name: "Primary" })).toBeTruthy();
    expect(nav.getByRole("separator", { name: "Resize sidebar" }).getAttribute("aria-valuenow")).toBe(
      String(SIDEBAR_COLLAPSED_WIDTH),
    );
    expect(localStorage.getItem("papyrus.sidebar.collapsed")).toBe("true");

    await user.click(nav.getByRole("button", { name: "Expand sidebar" }));
    expect(nav.getByText("Vendors / Support")).toBeTruthy();
  });

  it("resizes from its edge, and double-click puts it back", async () => {
    const nav = await sidebar();
    const edge = nav.getByRole("separator", { name: "Resize sidebar" });
    fireEvent.keyDown(edge, { key: "ArrowRight" });
    expect(edge.getAttribute("aria-valuenow")).toBe(String(SIDEBAR_WIDTH + 16));
    expect(localStorage.getItem("papyrus.sidebar.width")).toBe(String(SIDEBAR_WIDTH + 16));
    fireEvent.doubleClick(edge);
    expect(edge.getAttribute("aria-valuenow")).toBe(String(SIDEBAR_WIDTH));
  });

  it("collapses when dragged narrow, and keeps within bounds", () => {
    expect(resizedSidebar(80)).toEqual({ collapsed: true, width: null });
    expect(resizedSidebar(150)).toEqual({ collapsed: false, width: 180 });
    expect(resizedSidebar(300.4)).toEqual({ collapsed: false, width: 300 });
    expect(resizedSidebar(2000)).toEqual({ collapsed: false, width: SIDEBAR_MAX_WIDTH });
  });
});
