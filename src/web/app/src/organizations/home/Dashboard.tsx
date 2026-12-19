// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Anchor, Box, Button, Group, Paper, Progress, SimpleGrid, Stack, Text, Title } from "@mantine/core";
import {
  IconAddressBook,
  IconCalendarEvent,
  IconClock,
  IconEyeOff,
  IconFileText,
  IconHistory,
  IconHourglassLow,
  IconKey,
  IconMapPin,
  IconShieldCheck,
  IconStethoscope,
  IconTrendingUp,
} from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { useCan } from "../../auth/guards";
import { STRENGTH_COLORS, STRENGTH_LABELS, type StrengthScore } from "../../passwords/passwordStrength";
import type { HomeItem, OrganizationHome } from "./queries";
import classes from "./Home.module.css";

const SCORES: StrengthScore[] = [0, 1, 2, 3, 4];

/** The dashboard: two summary cards, then lists of what is in the organization. */
export function Dashboard({ organization, home }: { organization: string; home: OrganizationHome }) {
  const canCreate = useCan("documentation.create");
  const passwords = home.password_strength !== null;
  const add = (to: "passwords" | "documents", label: string) =>
    canCreate ? (
      <Anchor
        size="sm"
        renderRoot={(props) => (
          <Link
            to={to === "passwords" ? "/organizations/$shortId/passwords/new" : "/organizations/$shortId/documents"}
            params={{ shortId: organization }}
            {...props}
          />
        )}
      >
        {label}
      </Anchor>
    ) : undefined;

  return (
    <Stack gap="xl">
      <SimpleGrid cols={{ base: 1, md: 2 }} spacing="lg" maw="60rem">
        {home.password_strength !== null && (
          <PasswordStrength organization={organization} summary={home.password_strength} />
        )}
        <Health health={home.health} />
      </SimpleGrid>
      <SimpleGrid cols={{ base: 1, sm: 2, lg: 3 }} spacing="xl" verticalSpacing="xl">
        <Widget title="Recently Viewed By You" icon={<IconHistory aria-hidden size="1.25rem" stroke={1.5} />}>
          <ItemList organization={organization} items={home.recently_viewed} />
        </Widget>
        <Widget title="Important Contacts" icon={<IconAddressBook aria-hidden size="1.25rem" stroke={1.5} />}>
          <Nothing />
        </Widget>
        <Widget title="Recently Updated" icon={<IconClock aria-hidden size="1.25rem" stroke={1.5} />}>
          <ItemList organization={organization} items={home.recently_updated} />
        </Widget>
        {passwords && (
          <Widget
            title="Popular Passwords"
            icon={<IconTrendingUp aria-hidden size="1.25rem" stroke={1.5} />}
            footer={add("passwords", "Add Password")}
          >
            <ItemList organization={organization} items={home.popular_passwords} />
          </Widget>
        )}
        <Widget title="Upcoming Expirations" icon={<IconCalendarEvent aria-hidden size="1.25rem" stroke={1.5} />}>
          <Nothing />
        </Widget>
        <Widget title="Locations" icon={<IconMapPin aria-hidden size="1.25rem" stroke={1.5} />}>
          {home.locations.length === 0 ? (
            <Nothing />
          ) : (
            <ul className={classes.list}>
              {home.locations.map((l) => (
                <li key={l.id} className={classes.row}>
                  <IconMapPin aria-hidden size="1rem" stroke={1.5} className={classes.rowIcon} />
                  <Text size="sm" truncate>
                    {l.name}
                  </Text>
                </li>
              ))}
            </ul>
          )}
        </Widget>
      </SimpleGrid>
    </Stack>
  );
}

function Nothing() {
  return (
    <Text size="sm" c="dimmed">
      Nothing to show.
    </Text>
  );
}

/** One of the dashboard's lists: a title, its rows and maybe a link below. */
function Widget({
  title,
  icon,
  footer,
  children,
}: {
  title: string;
  icon: ReactNode;
  footer?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={title}>
      <Stack gap="xs">
        <Group gap="xs" wrap="nowrap">
          {icon}
          <Title order={3} size="h4" fw={400}>
            {title}
          </Title>
        </Group>
        {children}
        {footer !== undefined && <Box pt={4}>{footer}</Box>}
      </Stack>
    </section>
  );
}

/** Passwords and documents, each a link to its page. */
function ItemList({ organization, items }: { organization: string; items: readonly HomeItem[] }) {
  if (items.length === 0) return <Nothing />;
  return (
    <ul className={classes.list}>
      {items.map((i) => (
        <li key={`${i.kind}:${i.id}`} className={classes.row}>
          {i.kind === "password" ? (
            <IconKey aria-label="Password" size="1rem" stroke={1.5} className={classes.rowIcon} />
          ) : (
            <IconFileText aria-label="Document" size="1rem" stroke={1.5} className={classes.rowIcon} />
          )}
          <ItemLink organization={organization} item={i} />
        </li>
      ))}
    </ul>
  );
}

export function ItemLink({ organization, item }: { organization: string; item: HomeItem }) {
  return (
    <Anchor
      size="sm"
      truncate
      renderRoot={(props) =>
        item.kind === "password" ? (
          <Link
            to="/organizations/$shortId/passwords/$passwordId"
            params={{ shortId: organization, passwordId: String(item.short_id) }}
            {...props}
          />
        ) : (
          <Link
            to="/organizations/$shortId/documents/$documentId"
            params={{ shortId: organization, documentId: String(item.short_id) }}
            {...props}
          />
        )
      }
    >
      {item.name}
    </Anchor>
  );
}

/** How many passwords have each strength: a bar in proportion, then the counts. */
function PasswordStrength({
  organization,
  summary,
}: {
  organization: string;
  summary: NonNullable<OrganizationHome["password_strength"]>;
}) {
  const rated = summary.counts.reduce((a, b) => a + b, 0);
  return (
    <Paper withBorder p="md">
      <Stack gap="md">
        <Group justify="space-between" wrap="nowrap">
          <Group gap="xs" wrap="nowrap">
            <IconShieldCheck aria-hidden size="1.25rem" stroke={1.5} />
            <Title order={3} size="h5">
              Password Strength
            </Title>
          </Group>
          <Text size="xs" c="dimmed">
            {summary.total} total {summary.total === 1 ? "password" : "passwords"}
          </Text>
        </Group>
        <Progress.Root size="sm" aria-hidden>
          {rated === 0 ? (
            <Progress.Section value={100} color="gray" />
          ) : (
            SCORES.map((s) => (
              <Progress.Section
                key={s}
                value={((summary.counts[s] ?? 0) / rated) * 100}
                color={STRENGTH_COLORS[s]}
              />
            ))
          )}
        </Progress.Root>
        <SimpleGrid cols={5} spacing="xs">
          {SCORES.map((s) => (
            <Stack key={s} gap={2}>
              <Text size="xs" c="dimmed">
                {STRENGTH_LABELS[s]}
              </Text>
              <Text fw={600} c={STRENGTH_COLORS[s]}>
                {summary.counts[s] ?? 0}
              </Text>
            </Stack>
          ))}
        </SimpleGrid>
        <Box>
          <Button
            variant="default"
            size="xs"
            renderRoot={(props) => (
              <Link to="/organizations/$shortId/passwords" params={{ shortId: organization }} {...props} />
            )}
          >
            View Passwords
          </Button>
        </Box>
      </Stack>
    </Paper>
  );
}

/** Passwords and documents nobody has opened, and those not changed in a year. */
function Health({ health }: { health: OrganizationHome["health"] }) {
  return (
    <Paper withBorder p="md">
      <Stack gap="md">
        <Group gap="xs" wrap="nowrap">
          <IconStethoscope aria-hidden size="1.25rem" stroke={1.5} />
          <Title order={3} size="h5">
            Documentation Health
          </Title>
        </Group>
        <Group gap="xl">
          <Stat
            icon={<IconEyeOff aria-hidden size="1.25rem" stroke={1.5} />}
            value={health.not_viewed}
            label="Not Viewed"
            hint="Passwords and documents nobody has opened"
          />
          <Stat
            icon={<IconHourglassLow aria-hidden size="1.25rem" stroke={1.5} />}
            value={health.stale}
            label="Stale"
            hint="Not changed in a year"
          />
        </Group>
      </Stack>
    </Paper>
  );
}

function Stat({ icon, value, label, hint }: { icon: ReactNode; value: number; label: string; hint: string }) {
  return (
    <Group gap="sm" wrap="nowrap" title={hint}>
      <Box className={classes.statIcon}>{icon}</Box>
      <Stack gap={0}>
        <Text fw={600} size="lg">
          {value}
        </Text>
        <Text size="xs" c="dimmed">
          {label}
        </Text>
      </Stack>
    </Group>
  );
}
