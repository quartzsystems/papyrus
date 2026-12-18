// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { RequirePermission } from "../../../../../../auth/guards";
import { usePageTitle } from "../../../../../../components/usePageTitle";
import { useCurrentOrganization } from "../../../../../../organizations/OrganizationPage";
import { PasswordForm } from "../../../../../../passwords/PasswordForm";
import { passwordListQueryOptions } from "../../../../../../passwords/queries";
import { useCurrentPassword } from "./route";

export const Route = createFileRoute("/_app/organizations/$shortId/passwords/$passwordId/edit")({
  staticData: { crumb: "Edit" },
  component: () => (
    <RequirePermission permission="documentation.edit">
      <EditPasswordPage />
    </RequirePermission>
  ),
});

function EditPasswordPage() {
  const { shortId, passwordId } = Route.useParams();
  const navigate = useNavigate();
  const password = useCurrentPassword().data;
  usePageTitle(`Edit ${password?.name ?? "Password"}`);
  const list = useQuery(passwordListQueryOptions(shortId));
  const organizationName = useCurrentOrganization().data?.name ?? "this organization";
  const back = () => {
    void navigate({ to: "/organizations/$shortId/passwords/$passwordId", params: { shortId, passwordId } });
  };
  if (password === undefined) return null;
  return (
    <Stack gap="lg">
      <Title order={1}>Edit Password</Title>
      {password.archived_at !== null && (
        <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />} maw="52rem">
          This password is archived. Restore it to change it.
        </Alert>
      )}
      {list.isPending && (
        <Center py="xl" maw="52rem">
          <Loader size="sm" aria-label="Loading" />
        </Center>
      )}
      {list.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="52rem">
          The organization&rsquo;s folders could not be loaded. {list.error.message}
        </Alert>
      )}
      {list.data !== undefined && password.archived_at === null && (
        <PasswordForm
          organization={shortId}
          organizationName={organizationName}
          password={password}
          folders={list.data.folders}
          categories={list.data.categories}
          standardCategories={list.data.standard_categories}
          onDone={back}
        />
      )}
    </Stack>
  );
}
