// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  IconAddressBook,
  IconFileText,
  IconHome,
  IconKey,
  IconLifebuoy,
  IconMapPin,
  IconServer,
} from "@tabler/icons-react";
import type { Schemas } from "../api/client";

/** A page the sidebar can list, as the server names it. */
export type SidebarPage = Schemas["SidebarPage"];

/** A page of one organization, below /organizations/$shortId. */
export interface OrganizationSection {
  label: string;
  to:
    | "/organizations/$shortId"
    | "/organizations/$shortId/contacts"
    | "/organizations/$shortId/locations"
    | "/organizations/$shortId/passwords"
    | "/organizations/$shortId/documents"
    | "/organizations/$shortId/vendors"
    | "/organizations/$shortId/configurations";
  icon: typeof IconHome;
}

export const ORGANIZATION_HOME: OrganizationSection = {
  label: "Home",
  to: "/organizations/$shortId",
  icon: IconHome,
};

/** The pages the sidebar can list, by the server's name for each. */
export const SIDEBAR_PAGES: Readonly<Record<SidebarPage, OrganizationSection>> = {
  contacts: { label: "Contacts", to: "/organizations/$shortId/contacts", icon: IconAddressBook },
  locations: { label: "Locations", to: "/organizations/$shortId/locations", icon: IconMapPin },
  passwords: { label: "Passwords", to: "/organizations/$shortId/passwords", icon: IconKey },
  documents: { label: "Documents", to: "/organizations/$shortId/documents", icon: IconFileText },
  vendors: { label: "Vendors / Support", to: "/organizations/$shortId/vendors", icon: IconLifebuoy },
  configurations: {
    label: "Configurations",
    to: "/organizations/$shortId/configurations",
    icon: IconServer,
  },
};

/** Every page, in the built-in order. */
export const SIDEBAR_PAGE_ORDER: readonly SidebarPage[] = [
  "contacts",
  "locations",
  "passwords",
  "documents",
  "vendors",
  "configurations",
];
