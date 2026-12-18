// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Loader, Stack, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { RequirePermission } from "../../../../../auth/guards";
import {
  useCurrentOrganization,
  useOrganizationPageTitle,
} from "../../../../../organizations/OrganizationPage";
import { PasswordForm } from "../../../../../passwords/PasswordForm";
import { passwordListQueryOptions } from "../../../../../passwords/queries";

interface NewSearch {
  /** The folder to put it in. */
  folder?: string;
}

export const Route = createFileRoute("/_app/organizations/$shortId/passwords/new")({
  staticData: { crumb: "Create Password" },
  validateSearch: (search: Record<string, unknown>): NewSearch =>
    typeof search.folder === "string" && search.folder !== "" ? { folder: search.folder } : {},
  component: () => (
    <RequirePermission permission="documentation.create">
      <NewPasswordPage />
    </RequirePermission>
  ),
});

function NewPasswordPage() {
  useOrganizationPageTitle("Create Password");
  const organizationName = useCurrentOrganization().data?.name ?? "this organization";
  const { shortId } = Route.useParams();
  const { folder } = Route.useSearch();
  const navigate = useNavigate();
  const list = useQuery(passwordListQueryOptions(shortId));
  return (
    <Stack gap="lg">
      <Title order={1}>Create Password</Title>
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
      {list.data !== undefined && (
        <PasswordForm
          organization={shortId}
          organizationName={organizationName}
          password={null}
          folders={list.data.folders}
          categories={list.data.categories}
          standardCategories={list.data.standard_categories}
          initialFolder={list.data.folders.some((f) => f.id === folder) ? folder : null}
          onDone={(saved) => {
            if (saved === null) {
              void navigate({
                to: "/organizations/$shortId/passwords",
                params: { shortId },
                search: folder === undefined ? {} : { folder },
              });
            } else {
              void navigate({
                to: "/organizations/$shortId/passwords/$passwordId",
                params: { shortId, passwordId: String(saved.short_id) },
              });
            }
          }}
        />
      )}
    </Stack>
  );
}
