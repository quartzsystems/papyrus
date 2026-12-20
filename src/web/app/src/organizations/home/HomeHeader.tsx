// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Badge, Button, Group, Stack, Text, Title, Tooltip } from "@mantine/core";
import { IconPencil, IconStar, IconStarFilled } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCan } from "../../auth/guards";
import { OrganizationAvatar } from "../OrganizationAvatar";
import { useSetFavorite, type OrganizationDetail } from "../queries";

const LOGO = "2.5rem";

/**
 * The top of an organization's home: logo and name, its status and type,
 * and on the right its favorite star and Edit.
 */
export function HomeHeader({ org }: { org: OrganizationDetail }) {
  const canEdit = useCan("organizations.edit");
  const setFavorite = useSetFavorite();
  // The star follows a click at once; the organization catches up on reload.
  const favorite = setFavorite.isPending ? setFavorite.variables.favorite : org.favorite;
  const labels = [org.status?.name, org.type?.name].filter((l) => l !== undefined);
  const archived = org.archived_at !== null;

  return (
    <Group justify="space-between" align="flex-start" wrap="nowrap" gap="md">
      <Stack gap={2} miw={0}>
        {/* The logo sits centered on the name's line. */}
        <Group gap="md" wrap="nowrap" align="center" miw={0}>
          <OrganizationAvatar name={org.name} logoUrl={org.logo_url} size={LOGO} />
          <Title order={1} style={{ overflowWrap: "anywhere" }}>
            {org.name}
          </Title>
          {archived && (
            <Badge color="gray" variant="light">
              Archived
            </Badge>
          )}
        </Group>
        {labels.length > 0 && (
          // Under the name, not the logo.
          <Text size="sm" c="dimmed" pl={`calc(${LOGO} + var(--mantine-spacing-md))`}>
            {labels.join(" — ")}
          </Text>
        )}
      </Stack>
      <Group gap="xs" wrap="nowrap">
        <Tooltip label={favorite ? "Remove from favorites" : "Add to favorites"} openDelay={300}>
          <ActionIcon
            variant="subtle"
            color={favorite ? "yellow" : "gray"}
            size="lg"
            aria-label="Favorite"
            aria-pressed={favorite}
            onClick={() => {
              setFavorite.mutate({ id: org.id, favorite: !favorite });
            }}
          >
            {favorite ? (
              <IconStarFilled aria-hidden size="1.25rem" />
            ) : (
              <IconStar aria-hidden size="1.25rem" />
            )}
          </ActionIcon>
        </Tooltip>
        {canEdit && !archived && (
          <Button
            variant="default"
            leftSection={<IconPencil aria-hidden size="1rem" />}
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
    </Group>
  );
}
