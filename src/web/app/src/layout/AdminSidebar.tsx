// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useLocation } from "@tanstack/react-router";
import { adminPagesFor, type AdminPage } from "../admin/pages";
import { usePermissions } from "../auth/guards";
import { SidebarLink } from "./SidebarLink";
import { SidebarSection } from "./SidebarSection";

export function AdminSidebar() {
  const pathname = useLocation({ select: (location) => location.pathname });
  const pages = adminPagesFor(usePermissions());
  const link = ({ label, to, icon }: AdminPage) => (
    <SidebarLink
      key={to}
      label={label}
      icon={icon}
      active={pathname === to || pathname.startsWith(`${to}/`)}
      link={{ to }}
    />
  );
  const sections = [...new Set(pages.flatMap((p) => p.section ?? []))];
  return (
    <>
      <SidebarSection id="admin" title="Admin" level={2}>
        {pages.filter((p) => p.section === undefined).map(link)}
      </SidebarSection>
      {sections.map((section) => (
        <SidebarSection key={section} id={`admin.${section}`} title={section}>
          {pages.filter((p) => p.section === section).map(link)}
        </SidebarSection>
      ))}
    </>
  );
}
