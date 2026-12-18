// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { MantineProvider } from "@mantine/core";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { theme } from "../theme";
import { DataTable, type Column } from "./DataTable";

interface Row {
  name: string;
  size: number;
}

const ROWS: Row[] = [
  { name: "beta", size: 10 },
  { name: "Alpha", size: 2 },
  { name: "gamma", size: 100 },
];

const COLUMNS: Column<Row>[] = [
  { key: "name", header: "Name", sortValue: (r) => r.name, render: (r) => r.name },
  { key: "size", header: "Size", sortValue: (r) => r.size, render: (r) => String(r.size) },
  { key: "note", header: "Note", render: () => "—" },
];

function show() {
  render(
    <MantineProvider theme={theme} env="test">
      <DataTable id="test" label="Things" columns={COLUMNS} rows={ROWS} rowKey={(r) => r.name} />
    </MantineProvider>,
  );
  return within(screen.getByRole("table", { name: "Things" }));
}

/** The first cell of each body row. */
function firstColumn() {
  return within(screen.getByRole("table", { name: "Things" }))
    .getAllByRole("row")
    .slice(1)
    .map((row: HTMLElement) => row.querySelector("td")?.textContent);
}

beforeEach(() => {
  window.localStorage.clear();
});

describe("DataTable", () => {
  it("sorts A to Z, then Z to A, by text and by number", async () => {
    const user = userEvent.setup();
    const table = show();
    expect(firstColumn()).toEqual(["beta", "Alpha", "gamma"]);
    const name = table.getByRole("button", { name: "Name" });
    await user.click(name);
    expect(firstColumn()).toEqual(["Alpha", "beta", "gamma"]);
    expect(name.closest("th")?.getAttribute("aria-sort")).toBe("ascending");
    await user.click(name);
    expect(firstColumn()).toEqual(["gamma", "beta", "Alpha"]);
    expect(name.closest("th")?.getAttribute("aria-sort")).toBe("descending");
    await user.click(table.getByRole("button", { name: "Size" }));
    expect(firstColumn()).toEqual(["Alpha", "beta", "gamma"]);
    // A column without a sort value has no sort button.
    expect(table.queryByRole("button", { name: "Note" })).toBeNull();
  });

  it("resizes a column from the keyboard and remembers it", () => {
    const table = show();
    const grip = table.getByRole("separator", { name: "Resize Name column" });
    fireEvent.keyDown(grip, { key: "ArrowRight" });
    const width = Number(grip.getAttribute("aria-valuenow"));
    expect(width).toBeGreaterThan(0);
    fireEvent.keyDown(grip, { key: "ArrowRight" });
    expect(Number(grip.getAttribute("aria-valuenow"))).toBe(width + 16);
    const saved = JSON.parse(window.localStorage.getItem("papyrus.table.test.widths") ?? "{}") as Record<
      string,
      number
    >;
    expect(saved.name).toBe(width + 16);
    // Sized, the table still fills its box.
    expect(screen.getByRole("table", { name: "Things" }).style.width).toBe("100%");
    // Double-click puts that column back where it started, and only that one.
    const size = table.getByRole("separator", { name: "Resize Size column" });
    fireEvent.keyDown(size, { key: "ArrowRight" });
    const sizeWidth = Number(size.getAttribute("aria-valuenow"));
    fireEvent.doubleClick(grip);
    expect(Number(grip.getAttribute("aria-valuenow"))).toBe(width - 16);
    expect(Number(size.getAttribute("aria-valuenow"))).toBe(sizeWidth);
  });
});
