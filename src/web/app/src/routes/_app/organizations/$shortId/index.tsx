// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Button, Group, Paper, SimpleGrid, Stack, Text } from "@mantine/core";
import { IconPencil } from "@tabler/icons-react";
import { createFileRoute, Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { useCan } from "../../../../auth/guards";
import { OrganizationPage, useCurrentOrganization } from "../../../../organizations/OrganizationPage";
import { countryOptions } from "../../../../organizations/places";
import type { Location } from "../../../../organizations/queries";

export const Route = createFileRoute("/_app/organizations/$shortId/")({
  staticData: { crumb: "Home" },
  component: OrganizationHome,
});

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <Stack gap={2}>
      <Text size="xs" c="dimmed" fw={600} tt="uppercase">
        {label}
      </Text>
      <Text size="sm" component="div">
        {children}
      </Text>
    </Stack>
  );
}

function None() {
  return <Text span size="sm" c="dimmed">—</Text>;
}

/** A location's address, one line at a time. */
function Address({ location }: { location: Location }) {
  const country =
    location.country == null
      ? ""
      : (countryOptions().find((c) => c.value === location.country)?.label ?? location.country);
  const cityLine = [location.city, [location.region, location.postal_code].filter(Boolean).join(" ")]
    .filter(Boolean)
    .join(", ");
  const lines = [location.address_1, location.address_2, cityLine, country].filter(
    (l) => l !== "",
  );
  return (
    <>
      <Text size="sm" fw={500}>
        {location.name}
      </Text>
      {lines.map((line) => (
        <Text key={line} size="sm">
          {line}
        </Text>
      ))}
    </>
  );
}

/** An organization's overview: its type, status, primary location and description. */
function OrganizationHome() {
  const org = useCurrentOrganization().data;
  const canEdit = useCan("organizations.edit");
  if (org === undefined) return null;
  return (
    <OrganizationPage title="Home">
      <Paper withBorder p="md" maw="56rem">
        <Stack gap="md">
          <Group justify="space-between" align="flex-start" wrap="nowrap">
            <SimpleGrid cols={{ base: 1, sm: 3 }} spacing="lg" style={{ flex: 1 }}>
              <Field label="Type">{org.type?.name ?? <None />}</Field>
              <Field label="Status">{org.status?.name ?? <None />}</Field>
              <Field label="Primary Location">
                {org.primary_location === null ? (
                  <None />
                ) : (
                  <Address location={org.primary_location} />
                )}
              </Field>
            </SimpleGrid>
            {canEdit && org.archived_at === null && (
              <Button
                variant="default"
                size="xs"
                leftSection={<IconPencil aria-hidden size="0.875rem" />}
                renderRoot={(props) => (
                  <Link
                    to="/organizations/$shortId/edit"
                    params={{ shortId: String(org.short_id) }}
                    {...props}
                  />
                )}
              >
                Edit
              </Button>
            )}
          </Group>
          <Field label="Description">
            {org.description === "" ? (
              <None />
            ) : (
              <Text size="sm" style={{ whiteSpace: "pre-wrap" }}>
                {org.description}
              </Text>
            )}
          </Field>
        </Stack>
      </Paper>
    </OrganizationPage>
  );
}
