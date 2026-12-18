// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Table, UnstyledButton } from "@mantine/core";
import { IconChevronDown, IconChevronUp, IconSelector } from "@tabler/icons-react";
import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react";
import classes from "./DataTable.module.css";

/** One column of a [`DataTable`]. */
export interface Column<T> {
  key: string;
  /** The column's name: the header text, and how the column is announced. */
  header: string;
  /** Shown instead of the name, such as a select-all checkbox. */
  headerContent?: ReactNode;
  /** Shown in the sort button instead of the name, such as an icon. */
  headerLabel?: ReactNode;
  render: (row: T) => ReactNode;
  /** Sorts the rows on the page by this value; makes the column sortable. */
  sortValue?: (row: T) => string | number;
  /** Sortable by the server (with `onSortChange`). */
  sortable?: boolean;
  align?: "left" | "right" | "center";
  /** Starting width, such as "3rem", for narrow columns of icons. */
  width?: string;
  /** Default true. */
  resizable?: boolean;
}

export interface SortState {
  key: string;
  direction: "asc" | "desc";
}

interface Props<T> {
  /** Names the table for remembering its column widths. */
  id: string;
  label: string;
  columns: readonly Column<T>[];
  rows: readonly T[];
  rowKey: (row: T) => string;
  /** Sorting done elsewhere, such as by the server; omit to sort here. */
  sort?: SortState | null;
  onSortChange?: (sort: SortState) => void;
  /** The sort to start with when sorting here. */
  defaultSort?: SortState | null;
  minWidth?: string;
  highlightOnHover?: boolean;
  /** Content for a full-width row under `row`, or null for none. */
  renderExpanded?: (row: T) => ReactNode;
}

const MIN_WIDTH = 48;
const KEY_STEP = 16;
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

type Widths = Record<string, number>;

function storageKey(id: string) {
  return `papyrus.table.${id}.widths`;
}

/** Saved widths, if they still fit these columns. */
function loadWidths(id: string, keys: readonly string[]): Widths | null {
  try {
    const raw = window.localStorage.getItem(storageKey(id));
    if (raw === null) return null;
    const saved = JSON.parse(raw) as unknown;
    if (typeof saved !== "object" || saved === null) return null;
    const widths = saved as Record<string, unknown>;
    if (!keys.every((k) => typeof widths[k] === "number")) return null;
    return Object.fromEntries(keys.map((k) => [k, widths[k] as number]));
  } catch {
    return null;
  }
}

function saveWidths(id: string, widths: Widths | null) {
  try {
    if (widths === null) window.localStorage.removeItem(storageKey(id));
    else window.localStorage.setItem(storageKey(id), JSON.stringify(widths));
  } catch {
    // Storage may be full or off; widths then last until the page is left.
  }
}

function compare(a: string | number, b: string | number) {
  return typeof a === "number" && typeof b === "number"
    ? a - b
    : collator.compare(String(a), String(b));
}

/**
 * A table whose columns sort (click a header: A to Z, then Z to A) and resize
 * (drag a header's right edge, or focus it and use the arrow keys; double-click
 * to reset). Widths are remembered per table.
 */
export function DataTable<T>({
  id,
  label,
  columns,
  rows,
  rowKey,
  sort: controlledSort,
  onSortChange,
  defaultSort = null,
  minWidth = "40rem",
  highlightOnHover = true,
  renderExpanded,
}: Props<T>) {
  const keys = columns.map((c) => c.key);
  const [widths, setWidths] = useState<Widths | null>(() => loadWidths(id, keys));
  const [resizing, setResizing] = useState<string | null>(null);
  const [localSort, setLocalSort] = useState<SortState | null>(defaultSort);
  const headers = useRef(new Map<string, HTMLTableCellElement>());

  const serverSorted = onSortChange !== undefined;
  const sort = serverSorted ? (controlledSort ?? null) : localSort;

  useEffect(() => {
    if (resizing === null) saveWidths(id, widths);
  }, [id, widths, resizing]);

  const changeSort = (key: string) => {
    const next: SortState = {
      key,
      direction: sort?.key === key && sort.direction === "asc" ? "desc" : "asc",
    };
    if (serverSorted) onSortChange(next);
    else setLocalSort(next);
  };

  let shown = rows;
  if (!serverSorted && sort !== null) {
    const value = columns.find((c) => c.key === sort.key)?.sortValue;
    if (value !== undefined) {
      const sign = sort.direction === "asc" ? 1 : -1;
      shown = [...rows].sort((a, b) => sign * compare(value(a), value(b)));
    }
  }

  /** Every column's width as drawn now. */
  const measure = (): Widths =>
    Object.fromEntries(
      keys.map((k) => [k, Math.max(MIN_WIDTH, headers.current.get(k)?.offsetWidth ?? 120)]),
    );

  const startResize = (key: string, event: PointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    event.stopPropagation();
    const base = widths ?? measure();
    const startX = event.clientX;
    const start = base[key] ?? MIN_WIDTH;
    setWidths(base);
    setResizing(key);
    const move = (e: globalThis.PointerEvent) => {
      setWidths((w) => ({ ...(w ?? base), [key]: Math.max(MIN_WIDTH, start + e.clientX - startX) }));
    };
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
      setResizing(null);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
  };

  const resizeByKey = (key: string, event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === "ArrowLeft" ? -KEY_STEP : event.key === "ArrowRight" ? KEY_STEP : 0;
    if (step === 0) return;
    event.preventDefault();
    const base = widths ?? measure();
    setWidths({ ...base, [key]: Math.max(MIN_WIDTH, (base[key] ?? MIN_WIDTH) + step) });
  };

  const total = widths === null ? null : keys.reduce((sum, k) => sum + (widths[k] ?? 0), 0);

  return (
    <Table.ScrollContainer minWidth={total === null ? minWidth : 0}>
      <Table
        highlightOnHover={highlightOnHover}
        verticalSpacing="xs"
        aria-label={label}
        className={widths === null ? undefined : classes.fixed}
        style={total === null ? undefined : { tableLayout: "fixed", width: total }}
      >
        <colgroup>
          {columns.map((c) => (
            <col key={c.key} style={{ width: widths?.[c.key] ?? c.width }} />
          ))}
        </colgroup>
        <Table.Thead>
          <Table.Tr>
            {columns.map((c) => {
              const sortable = c.sortValue !== undefined || (serverSorted && c.sortable === true);
              const sorted = sort?.key === c.key ? sort.direction : null;
              const SortIcon =
                sorted === "asc" ? IconChevronUp : sorted === "desc" ? IconChevronDown : IconSelector;
              return (
                <Table.Th
                  key={c.key}
                  ref={(el) => {
                    if (el === null) headers.current.delete(c.key);
                    else headers.current.set(c.key, el);
                  }}
                  className={classes.th}
                  ta={c.align}
                  aria-sort={
                    !sortable
                      ? undefined
                      : sorted === "asc"
                        ? "ascending"
                        : sorted === "desc"
                          ? "descending"
                          : "none"
                  }
                  aria-label={c.headerContent === undefined ? undefined : c.header}
                >
                  {c.headerContent ??
                    (sortable ? (
                      <UnstyledButton
                        aria-label={c.headerLabel === undefined ? undefined : c.header}
                        className={classes.sort}
                        data-sorted={sorted === null ? undefined : true}
                        onClick={() => {
                          changeSort(c.key);
                        }}
                      >
                        <span className={classes.sortLabel}>{c.headerLabel ?? c.header}</span>
                        <SortIcon aria-hidden size="0.875rem" stroke={1.75} className={classes.sortIcon} />
                      </UnstyledButton>
                    ) : (
                      c.header
                    ))}
                  {c.resizable !== false && (
                    <div
                      role="separator"
                      aria-orientation="vertical"
                      aria-label={`Resize ${c.header} column`}
                      aria-valuenow={widths?.[c.key]}
                      tabIndex={0}
                      className={classes.handle}
                      data-active={resizing === c.key ? true : undefined}
                      onPointerDown={(e) => {
                        startResize(c.key, e);
                      }}
                      onKeyDown={(e) => {
                        resizeByKey(c.key, e);
                      }}
                      onDoubleClick={() => {
                        setWidths(null);
                      }}
                      onClick={(e) => {
                        e.stopPropagation();
                      }}
                    />
                  )}
                </Table.Th>
              );
            })}
          </Table.Tr>
        </Table.Thead>
        <Table.Tbody>
          {shown.map((row) => {
            const key = rowKey(row);
            const expanded = renderExpanded?.(row) ?? null;
            return (
              <Fragment key={key}>
                <Table.Tr>
                  {columns.map((c) => (
                    <Table.Td key={c.key} ta={c.align} className={classes.cell}>
                      {c.render(row)}
                    </Table.Td>
                  ))}
                </Table.Tr>
                {expanded !== null && (
                  <Table.Tr>
                    <Table.Td colSpan={columns.length}>{expanded}</Table.Td>
                  </Table.Tr>
                )}
              </Fragment>
            );
          })}
        </Table.Tbody>
      </Table>
    </Table.ScrollContainer>
  );
}
