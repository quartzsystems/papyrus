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

/** The sidebar's Primary group, in order. */
export const PRIMARY_SECTIONS: readonly OrganizationSection[] = [
  { label: "Contacts", to: "/organizations/$shortId/contacts", icon: IconAddressBook },
  { label: "Locations", to: "/organizations/$shortId/locations", icon: IconMapPin },
  { label: "Passwords", to: "/organizations/$shortId/passwords", icon: IconKey },
  { label: "Documents", to: "/organizations/$shortId/documents", icon: IconFileText },
  { label: "Vendors / Support", to: "/organizations/$shortId/vendors", icon: IconLifebuoy },
  { label: "Configurations", to: "/organizations/$shortId/configurations", icon: IconServer },
];
