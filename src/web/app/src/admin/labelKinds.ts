// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { LabelKind } from "../organizations/queries";

/** How the Admin pages name organization types and statuses. */
export interface LabelKindText {
  /** Page title, such as "Organization Types". */
  title: string;
  /** For buttons and modal titles, such as "Type". */
  singular: string;
  /** In sentences, such as "type". */
  noun: string;
  /** What the list is for. */
  description: string;
}

export const LABEL_KIND_TEXT: Record<LabelKind, LabelKindText> = {
  type: {
    title: "Organization Types",
    singular: "Type",
    noun: "type",
    description:
      "The kinds of organization to choose from, such as Client or Vendor. Anyone who can create organizations can also add one while filling in an organization.",
  },
  status: {
    title: "Organization Statuses",
    singular: "Status",
    noun: "status",
    description:
      "Where an organization stands, such as Active or Inactive. Anyone who can create organizations can also add one while filling in an organization.",
  },
};
