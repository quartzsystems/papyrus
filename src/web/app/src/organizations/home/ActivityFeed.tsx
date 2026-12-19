// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Box, Button, Center, Group, Loader, Paper, Stack, Text, Title, Tooltip } from "@mantine/core";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { IconActivity, IconAlertCircle } from "@tabler/icons-react";
import { useState } from "react";
import { UserAvatar } from "../../components/UserAvatar";
import { relativeTime } from "../../passwords/PasswordPage";
import { actionWords } from "../../activity/words";
import { ItemLink } from "./Dashboard";
import { activityQueryOptions, type ActivityEntry } from "./queries";
import classes from "./Home.module.css";

/** Shown at first; Show more adds `MORE` at a time, up to `MOST`. */
const FIRST = 6;
const MORE = 20;
const MOST = 100;
const DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

/** Who changed what in the organization lately, newest first. */
export function ActivityFeed({ organization }: { organization: string }) {
  const [limit, setLimit] = useState(FIRST);
  const feed = useQuery({
    ...activityQueryOptions(organization, limit),
    placeholderData: keepPreviousData,
  });
  const entries = feed.data ?? [];

  return (
    <Paper withBorder p="md">
      <Stack gap="sm">
        <Group gap="xs" wrap="nowrap">
          <IconActivity aria-hidden size="1.25rem" stroke={1.5} />
          <Title order={2} size="h4" fw={400}>
            Activity Feed
          </Title>
        </Group>
        {feed.error !== null && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            The activity could not be loaded. {feed.error.message}
          </Alert>
        )}
        {feed.isPending && (
          <Center py="md">
            <Loader size="sm" aria-label="Loading activity" />
          </Center>
        )}
        {feed.data !== undefined && entries.length === 0 && (
          <Text size="sm" c="dimmed">
            Nothing has happened here yet.
          </Text>
        )}
        {entries.length > 0 && (
          <ul className={classes.feed} aria-label="Activity">
            {entries.map((e) => (
              <Entry key={e.id} organization={organization} entry={e} />
            ))}
          </ul>
        )}
        {entries.length === limit && limit < MOST && (
          <Box>
            <Button
              variant="subtle"
              size="compact-sm"
              loading={feed.isFetching}
              onClick={() => {
                setLimit((l) => Math.min(l + MORE, MOST));
              }}
            >
              Show more
            </Button>
          </Box>
        )}
      </Stack>
    </Paper>
  );
}

function Entry({ organization, entry: e }: { organization: string; entry: ActivityEntry }) {
  const words = actionWords(e.action);
  const who = e.actor_name ?? "Someone";
  return (
    <li className={classes.entry}>
      <UserAvatar user={{ avatar_url: e.actor_avatar_url }} size="md" />
      <Stack gap={2} miw={0}>
        <Text size="sm" style={{ overflowWrap: "anywhere" }}>
          <Text span inherit fw={600}>
            {who}
          </Text>{" "}
          {words.verb}
          {words.noun !== undefined && <> {words.noun}</>}
          {e.item !== null && (
            <>
              {" "}
              <ItemLink organization={organization} item={e.item} />
            </>
          )}
          .
        </Text>
        <Tooltip label={DATE.format(new Date(e.at))} openDelay={300}>
          <Text size="xs" c="dimmed" w="fit-content">
            {relativeTime(e.at)}
          </Text>
        </Tooltip>
      </Stack>
    </li>
  );
}
