// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useQuery } from "@tanstack/react-query";
import { useLocation, useParams } from "@tanstack/react-router";
import { organizationQueryOptions } from "../organizations/queries";
import {
  ORGANIZATION_HOME,
  PRIMARY_SECTIONS,
  type OrganizationSection,
} from "../organizations/sections";
import classes from "./Sidebar.module.css";
import { SidebarLink } from "./SidebarLink";
import { SidebarSection } from "./SidebarSection";

/** The sidebar inside one organization: Home, then its Primary pages. */
export function OrganizationSidebar() {
  const pathname = useLocation({ select: (location) => location.pathname });
  // Not `from` the route: the route names this sidebar, so its types would loop.
  const shortId = useParams({ strict: false }).shortId ?? "";
  const home = `/organizations/${shortId}`;
  const organization = useQuery(organizationQueryOptions(shortId));
  // What each section holds, for the ones that exist so far.
  const counts: Partial<Record<OrganizationSection["to"], number>> = {
    "/organizations/$shortId/passwords": organization.data?.password_count,
    "/organizations/$shortId/documents": organization.data?.document_count,
  };
  const link = ({ label, to, icon }: OrganizationSection) => {
    const path = to.replace("$shortId", shortId);
    return (
      <SidebarLink
        key={to}
        label={label}
        icon={icon}
        // Home is marked only on itself, not on the pages below it.
        active={to === ORGANIZATION_HOME.to ? pathname === home : pathname.startsWith(path)}
        count={counts[to]}
        link={{ to, params: { shortId }, activeOptions: { exact: to === ORGANIZATION_HOME.to } }}
      />
    );
  };
  return (
    <div className={classes.top}>
      {link(ORGANIZATION_HOME)}
      <SidebarSection id="organization.primary" title="Primary">
        {PRIMARY_SECTIONS.map(link)}
      </SidebarSection>
    </div>
  );
}
