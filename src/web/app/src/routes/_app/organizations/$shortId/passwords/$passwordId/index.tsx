// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { usePageTitle } from "../../../../../../components/usePageTitle";
import { useCurrentOrganization } from "../../../../../../organizations/OrganizationPage";
import { PasswordPage } from "../../../../../../passwords/PasswordPage";
import { useCurrentPassword } from "./route";

export const Route = createFileRoute("/_app/organizations/$shortId/passwords/$passwordId/")({
  component: ShowPassword,
});

function ShowPassword() {
  const { shortId } = Route.useParams();
  const navigate = useNavigate();
  const password = useCurrentPassword().data;
  const organizationName = useCurrentOrganization().data?.name ?? "this organization";
  usePageTitle(password?.name ?? "Password");
  if (password === undefined) return null;
  return (
    <PasswordPage
      organization={shortId}
      organizationName={organizationName}
      password={password}
      onArchived={() => {
        void navigate({ to: "/organizations/$shortId/passwords", params: { shortId } });
      }}
    />
  );
}
