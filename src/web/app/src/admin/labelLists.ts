// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The Admin lists under Default Types, each with its own data: one page,
// LabelsPage, shows any of them.

import {
  useMutation,
  useQuery,
  type UseMutationResult,
  type UseQueryResult,
} from "@tanstack/react-query";
import {
  documentStatusesQueryOptions,
  useArchiveDocumentStatus,
  useCreateDocumentStatus,
  useUpdateDocumentStatus,
  type DocumentStatusSummary,
} from "../documents/statuses";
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
import {
  LABEL_KIND_TEXT,
  type AdminLabelKind,
  type LabelKindText,
} from "./labelKinds";

/** One entry of a list, with how many things have it. */
export interface LabelRow {
  id: string;
  name: string;
  count: number;
  /** The color of its dot, for lists whose entries have one. */
  color?: string;
}

/** What the add and rename form sends: a color only for lists with one. */
export interface LabelInput {
  name: string;
  color?: string;
}

export interface LabelList {
  kind: AdminLabelKind;
  text: LabelKindText;
  /** Keeps the table's column widths apart from other tables'. */
  tableId: string;
  /** Entries have a dot color, picked with the name. */
  withColor?: boolean;
  useRows: () => UseQueryResult<LabelRow[]>;
  useCreate: () => UseMutationResult<unknown, Error, LabelInput>;
  useRename: () => UseMutationResult<
    unknown,
    Error,
    LabelInput & { id: string }
  >;
  useArchive: () => UseMutationResult<void, Error, string>;
}

const organizationRows = (labels: LabelSummary[]): LabelRow[] =>
  labels.map((l) => ({ id: l.id, name: l.name, count: l.organization_count }));

const categoryRows = (categories: PasswordCategorySummary[]): LabelRow[] =>
  categories.map((c) => ({ id: c.id, name: c.name, count: c.password_count }));

const statusRows = (statuses: DocumentStatusSummary[]): LabelRow[] =>
  statuses.map((s) => ({
    id: s.id,
    name: s.name,
    count: s.document_count,
    color: s.color,
  }));

/** Takes the form's input for a mutation that wants only a name (and an id). */
function useByName<I, V>(
  mutation: UseMutationResult<unknown, Error, V>,
  of: (input: I) => V,
) {
  return useMutation({
    mutationFn: (input: I) => mutation.mutateAsync(of(input)),
  });
}

function useDocumentStatusRows() {
  return useQuery({ ...documentStatusesQueryOptions, select: statusRows });
}

function useCreateStatus() {
  const create = useCreateDocumentStatus();
  return useMutation({
    mutationFn: ({ name, color }: LabelInput) =>
      create.mutateAsync({ name, color: color ?? "gray" }),
  });
}

function useTypeRows() {
  return useQuery({ ...labelsQueryOptions("type"), select: organizationRows });
}

function useStatusRows() {
  return useQuery({
    ...labelsQueryOptions("status"),
    select: organizationRows,
  });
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
    useCreate: () =>
      useByName(useCreateLabel("type"), (i: LabelInput) => i.name),
    useRename: () =>
      useByName(useRenameLabel("type"), (i: LabelInput & { id: string }) => i),
    useArchive: () => useArchiveLabel("type"),
  },
  status: {
    kind: "status",
    text: LABEL_KIND_TEXT.status,
    tableId: "organization-statuses",
    useRows: useStatusRows,
    useCreate: () =>
      useByName(useCreateLabel("status"), (i: LabelInput) => i.name),
    useRename: () =>
      useByName(
        useRenameLabel("status"),
        (i: LabelInput & { id: string }) => i,
      ),
    useArchive: () => useArchiveLabel("status"),
  },
  category: {
    kind: "category",
    text: LABEL_KIND_TEXT.category,
    tableId: "password-categories",
    useRows: useCategoryRows,
    useCreate: () =>
      useByName(useCreatePasswordCategory(), (i: LabelInput) => i.name),
    useRename: () =>
      useByName(
        useRenamePasswordCategory(),
        (i: LabelInput & { id: string }) => i,
      ),
    useArchive: useArchivePasswordCategory,
  },
  documentStatus: {
    kind: "documentStatus",
    text: LABEL_KIND_TEXT.documentStatus,
    tableId: "document-statuses",
    withColor: true,
    useRows: useDocumentStatusRows,
    useCreate: useCreateStatus,
    useRename: () =>
      useByName(
        useUpdateDocumentStatus(),
        (i: LabelInput & { id: string }) => i,
      ),
    useArchive: useArchiveDocumentStatus,
  },
};
