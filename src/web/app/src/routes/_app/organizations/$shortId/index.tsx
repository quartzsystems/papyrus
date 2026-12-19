// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Center, Divider, Loader, Stack } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import { IconAlertCircle } from "@tabler/icons-react";
import { createFileRoute } from "@tanstack/react-router";
import { ActivityFeed } from "../../../../organizations/home/ActivityFeed";
import { Dashboard } from "../../../../organizations/home/Dashboard";
import { HomeHeader } from "../../../../organizations/home/HomeHeader";
import { QuickNotes } from "../../../../organizations/home/QuickNotes";
import { homeQueryOptions } from "../../../../organizations/home/queries";
import {
  useCurrentOrganization,
  useOrganizationPageTitle,
} from "../../../../organizations/OrganizationPage";

export const Route = createFileRoute("/_app/organizations/$shortId/")({
  // The home page has its own header, with the star and Edit.
  staticData: { crumb: "Home", organizationHeader: false },
  component: OrganizationHome,
});

/**
 * An organization's home: its name, status and type; its Quick Notes; a
 * dashboard of what is in it; and who changed what lately.
 */
function OrganizationHome() {
  useOrganizationPageTitle();
  const { shortId } = Route.useParams();
  const org = useCurrentOrganization().data;
  const home = useQuery(homeQueryOptions(shortId));
  if (org === undefined) return null;

  return (
    <Stack gap="lg">
      <HomeHeader org={org} />
      {home.error !== null && (
        <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />} maw="40rem">
          The home page could not be loaded. {home.error.message}
        </Alert>
      )}
      {home.isPending && (
        <Center py="xl">
          <Loader size="sm" aria-label="Loading" />
        </Center>
      )}
      {home.data !== undefined && (
        <>
          {home.data.quick_notes !== null && (
            <QuickNotes
              organizationId={org.id}
              notes={home.data.quick_notes}
              canEdit={home.data.can_edit_quick_notes}
            />
          )}
          <Divider />
          <Dashboard organization={shortId} home={home.data} />
          <Divider />
          <ActivityFeed organization={shortId} />
        </>
      )}
    </Stack>
  );
}
