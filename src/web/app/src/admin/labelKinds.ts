// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

/** The lists kept on the Admin pages under Default Types. */
export type AdminLabelKind = "type" | "status" | "category" | "documentStatus";

/** How the Admin pages name one of those lists. */
export interface LabelKindText {
  /** Page title, such as "Organization Types". */
  title: string;
  /** For buttons and modal titles, such as "Type". */
  singular: string;
  /** In sentences, such as "type". */
  noun: string;
  /** What the list is for. */
  description: string;
  /** What has one, singular then plural, such as organization(s). */
  holder: readonly [string, string];
  /** Header of the column counting them, such as "Organizations". */
  countHeader: string;
  /** Where an archived one stops being offered, ending a sentence. */
  offered: string;
  /** What else a rename changes, if anything. */
  renameNote?: string;
}

const ORGANIZATION_NOTE =
  "Anyone who can create organizations can also add one while filling in an organization.";

export const LABEL_KIND_TEXT: Record<AdminLabelKind, LabelKindText> = {
  type: {
    title: "Organization Types",
    singular: "Type",
    noun: "type",
    description: `The kinds of organization to choose from, such as Client or Vendor. ${ORGANIZATION_NOTE}`,
    holder: ["organization", "organizations"],
    countHeader: "Organizations",
    offered: "when creating or editing organizations",
  },
  status: {
    title: "Organization Statuses",
    singular: "Status",
    noun: "status",
    description: `Where an organization stands, such as Active or Inactive. ${ORGANIZATION_NOTE}`,
    holder: ["organization", "organizations"],
    countHeader: "Organizations",
    offered: "when creating or editing organizations",
  },
  category: {
    title: "Password Categories",
    singular: "Category",
    noun: "category",
    description:
      "Suggested for a password's category in every organization, such as Network or Email. A password can still have a category that is not on the list.",
    holder: ["password", "passwords"],
    countHeader: "Passwords",
    offered: "as a category for passwords",
    renameNote:
      "Passwords in every organization that have it get the new name.",
  },
  documentStatus: {
    title: "Document Statuses",
    singular: "Status",
    noun: "status",
    description:
      "Where a document stands, such as Draft or Complete, shown as a dot of its color beside the document in every organization.",
    holder: ["document", "documents"],
    countHeader: "Documents",
    offered: "for documents",
    renameNote: "Documents that have it show the new name and color.",
  },
};
