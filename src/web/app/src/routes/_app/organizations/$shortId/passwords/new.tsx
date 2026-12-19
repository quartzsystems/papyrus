// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Anchor, Center, Loader, Stack, Text, Title } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import { RequirePermission } from "../../../../../auth/guards";
import {
  useCurrentOrganization,
  useOrganizationPageTitle,
} from "../../../../../organizations/OrganizationPage";
import { PasswordForm } from "../../../../../passwords/PasswordForm";
import { passwordListQueryOptions } from "../../../../../passwords/queries";
import { documentQueryOptions } from "../../../../../documents/queries";
import { folderParam } from "../../../../../folders/tree";

interface NewSearch {
  /** The folder to put it in. */
  folder?: number;
  /** The short id of the document to embed it in. */
  document?: number;
}

function documentParam(search: Record<string, unknown>): { document?: number } {
  const raw = search.document;
  const n = typeof raw === "number" ? raw : typeof raw === "string" ? Number(raw) : Number.NaN;
  return Number.isSafeInteger(n) && n > 0 ? { document: n } : {};
}

export const Route = createFileRoute("/_app/organizations/$shortId/passwords/new")({
  staticData: { crumb: "Create Password" },
  validateSearch: (search: Record<string, unknown>): NewSearch => ({
    ...folderParam(search),
    ...documentParam(search),
  }),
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
  const { folder, document: documentShortId } = Route.useSearch();
  const navigate = useNavigate();
  const list = useQuery(passwordListQueryOptions(shortId));
  // Made from a document, it is embedded in it, and goes back there when done.
  const embedding = documentShortId !== undefined;
  const doc = useQuery({
    ...documentQueryOptions(String(documentShortId ?? "")),
    enabled: embedding,
  });
  const backToDocument = () => {
    void navigate({
      to: "/organizations/$shortId/documents/$documentId",
      params: { shortId, documentId: String(documentShortId) },
    });
  };
  const ready = list.data !== undefined && (!embedding || doc.data !== undefined);
  return (
    <Stack gap="lg">
      <Stack gap={4}>
        <Title order={1}>{embedding ? "Create Embedded Password" : "Create Password"}</Title>
        {embedding && doc.data !== undefined && (
          <Text size="sm" c="dimmed">
            Embedded in{" "}
            <Anchor
              size="sm"
              renderRoot={(props) => (
                <Link
                  to="/organizations/$shortId/documents/$documentId"
                  params={{ shortId, documentId: String(documentShortId) }}
                  {...props}
                />
              )}
            >
              {doc.data.name}
            </Anchor>
            , and related to it.
          </Text>
        )}
      </Stack>
      {(list.isPending || (embedding && doc.isPending)) && (
        <Center py="xl" maw="52rem">
          <Loader size="sm" aria-label="Loading" />
        </Center>
      )}
      {list.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="52rem">
          The organization&rsquo;s folders could not be loaded. {list.error.message}
        </Alert>
      )}
      {doc.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="52rem">
          The document could not be loaded. {doc.error.message}
        </Alert>
      )}
      {ready && (
        <PasswordForm
          organization={shortId}
          organizationName={organizationName}
          password={null}
          categories={list.data.categories}
          standardCategories={list.data.standard_categories}
          initialFolder={list.data.folders.find((f) => f.short_id === folder)?.id ?? null}
          document={doc.data?.id ?? null}
          onDone={(saved) => {
            if (embedding) {
              backToDocument();
            } else if (saved === null) {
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
