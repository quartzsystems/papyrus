// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The Admin lists under Default Types, each with its own data: one page,
// LabelsPage, shows any of them.

import { useQuery, type UseMutationResult, type UseQueryResult } from "@tanstack/react-query";
import {
  labelsQueryOptions,
  useArchiveLabel,
  useCreateLabel,
  useRenameLabel,
  type LabelSummary,
} from "../organizations/queries";
import {
  passwordCategoriesQueryOptions,
  useArchivePasswordCategory,
  useCreatePasswordCategory,
  useRenamePasswordCategory,
  type PasswordCategorySummary,
} from "../passwords/categories";
import { LABEL_KIND_TEXT, type AdminLabelKind, type LabelKindText } from "./labelKinds";

/** One entry of a list, with how many things have it. */
export interface LabelRow {
  id: string;
  name: string;
  count: number;
}

export interface LabelList {
  kind: AdminLabelKind;
  text: LabelKindText;
  /** Keeps the table's column widths apart from other tables'. */
  tableId: string;
  useRows: () => UseQueryResult<LabelRow[]>;
  useCreate: () => UseMutationResult<unknown, Error, string>;
  useRename: () => UseMutationResult<unknown, Error, { id: string; name: string }>;
  useArchive: () => UseMutationResult<void, Error, string>;
}

const organizationRows = (labels: LabelSummary[]): LabelRow[] =>
  labels.map((l) => ({ id: l.id, name: l.name, count: l.organization_count }));

const categoryRows = (categories: PasswordCategorySummary[]): LabelRow[] =>
  categories.map((c) => ({ id: c.id, name: c.name, count: c.password_count }));

function useTypeRows() {
  return useQuery({ ...labelsQueryOptions("type"), select: organizationRows });
}

function useStatusRows() {
  return useQuery({ ...labelsQueryOptions("status"), select: organizationRows });
}

function useCategoryRows() {
  return useQuery({ ...passwordCategoriesQueryOptions, select: categoryRows });
}

export const LABEL_LISTS: Record<AdminLabelKind, LabelList> = {
  type: {
    kind: "type",
    text: LABEL_KIND_TEXT.type,
    tableId: "organization-types",
    useRows: useTypeRows,
    useCreate: () => useCreateLabel("type"),
    useRename: () => useRenameLabel("type"),
    useArchive: () => useArchiveLabel("type"),
  },
  status: {
    kind: "status",
    text: LABEL_KIND_TEXT.status,
    tableId: "organization-statuses",
    useRows: useStatusRows,
    useCreate: () => useCreateLabel("status"),
    useRename: () => useRenameLabel("status"),
    useArchive: () => useArchiveLabel("status"),
  },
  category: {
    kind: "category",
    text: LABEL_KIND_TEXT.category,
    tableId: "password-categories",
    useRows: useCategoryRows,
    useCreate: useCreatePasswordCategory,
    useRename: useRenamePasswordCategory,
    useArchive: useArchivePasswordCategory,
  },
};
