// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Anchor,
  Badge,
  Button,
  Box,
  Group,
  RingProgress,
  Stack,
  Text,
  Title,
  Tooltip,
} from "@mantine/core";
import { IconExternalLink, IconEye, IconEyeOff } from "@tabler/icons-react";
import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { CopyButton } from "./CopyButton";
import { useAutoHide } from "./reveal";
import type { StrengthScore } from "./passwordStrength";
import {
  oneTimeCode,
  openableUrl,
  revealPassword,
  type OneTimeCode,
  type PasswordDetail,
} from "./queries";
import { StrengthMeter } from "./StrengthMeter";
import classes from "./PasswordPage.module.css";

const DATE = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });
const RELATIVE = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });

/** "3 months ago", "yesterday", "just now". */
export function relativeTime(iso: string, now = Date.now()): string {
  const seconds = (new Date(iso).getTime() - now) / 1000;
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ["year", 365 * 24 * 3600],
    ["month", 30 * 24 * 3600],
    ["week", 7 * 24 * 3600],
    ["day", 24 * 3600],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, size] of units) {
    if (Math.abs(seconds) >= size) return RELATIVE.format(Math.round(seconds / size), unit);
  }
  return "just now";
}

/** One labeled line of the password's details. */
function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className={classes.field}>
      <Text size="sm" c="dimmed" fw={500} className={classes.label}>
        {label}
      </Text>
      <div className={classes.value}>{children}</div>
    </div>
  );
}

function None() {
  return (
    <Text span size="sm" c="dimmed">
      —
    </Text>
  );
}

interface Props {
  /** The organization's short id. */
  organization: string;
  password: PasswordDetail;
  /**
   * The saved version `password` is, if not the live one: showing and copying
   * its value and code read that version's.
   */
  version?: number;
}

/**
 * A stored password: its fields, its value and one-time code on request, and
 * its notes. Editing, archiving and access are in the sidebar beside it.
 */
export function PasswordPage({ organization, password: p, version }: Props) {
  const archived = p.archived_at !== null;
  const url = openableUrl(p.url);

  return (
    <Stack gap="lg">
      <Group gap="sm" wrap="nowrap" miw={0} align="baseline">
        <Title order={1} style={{ overflowWrap: "anywhere" }}>
          {p.name}
          {p.category !== "" && (
            <Text span inherit c="dimmed" fw={300} ml="sm">
              {p.category}
            </Text>
          )}
        </Title>
        {archived && (
          <Badge color="gray" variant="light">
            Archived
          </Badge>
        )}
      </Group>

      <Box maw="56rem">
        <Field label="Password Strength">
          {p.strength === null ? <None /> : <StrengthMeter score={p.strength as StrengthScore} />}
        </Field>
        <Field label="Username">
          {p.username === "" ? (
            <None />
          ) : (
            <Group gap="xs" wrap="nowrap">
              <Text size="sm" className={classes.secret}>
                {p.username}
              </Text>
              <CopyButton label="Copy Username" value={() => p.username} />
            </Group>
          )}
        </Field>
        <Field label="Password">
          {p.has_password ? <PasswordValue id={p.id} version={version} /> : <None />}
        </Field>
        {p.has_otp && (
          <Field label="One-Time Password">
            <OneTimeValue id={p.id} version={version} />
          </Field>
        )}
        <Field label="URL">
          {url === null ? (
            <None />
          ) : (
            <Group gap="xs" wrap="nowrap">
              <Anchor href={url} target="_blank" rel="noopener noreferrer" size="sm" truncate>
                {p.url}
              </Anchor>
              <Tooltip label="Open in new tab" openDelay={400}>
                <ActionIcon
                  variant="subtle"
                  color="gray"
                  aria-label="Open in New Tab"
                  component="a"
                  href={url}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  <IconExternalLink aria-hidden size="1rem" stroke={1.75} />
                </ActionIcon>
              </Tooltip>
            </Group>
          )}
        </Field>
        {p.folder_name !== null && (
          <Field label="Folder">
            <Anchor
              size="sm"
              renderRoot={(props) => (
                <Link
                  to="/organizations/$shortId/passwords"
                  params={{ shortId: organization }}
                  search={{ folder: p.folder_short_id ?? undefined }}
                  {...props}
                />
              )}
            >
              {p.folder_name}
            </Anchor>
          </Field>
        )}
      </Box>

      {p.notes.trim() !== "" && (
        <Stack gap="xs" maw="56rem">
          <Title order={2} size="h4" fw={400}>
            Notes
          </Title>
          <Text size="sm" style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
            {p.notes}
          </Text>
        </Stack>
      )}

      <Box maw="56rem">
        <Field label="Password Changed">
          {p.password_changed_at === null ? (
            <Text size="sm">Never</Text>
          ) : (
            <Tooltip label={DATE.format(new Date(p.password_changed_at))} openDelay={300}>
              <Text size="sm" span>
                {relativeTime(p.password_changed_at)}
              </Text>
            </Tooltip>
          )}
        </Field>
      </Box>
    </Stack>
  );
}

/**
 * The value, masked until shown. Showing and copying each fetch it, and are
 * audited. Shown, it hides again after 30 seconds or when the tab is hidden.
 */
function PasswordValue({ id, version }: { id: string; version?: number }) {
  const [shown, setShown] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useAutoHide(shown !== null, () => {
    setShown(null);
  });
  const show = () => {
    revealPassword(id, version).then(
      (v) => {
        setFailed(null);
        setShown(v);
      },
      (e: unknown) => {
        setFailed(e instanceof Error ? e.message : "The password could not be shown.");
      },
    );
  };
  return (
    <Group gap="xs" wrap="nowrap">
      {shown === null ? (
        <Button
          variant="default"
          size="compact-sm"
          leftSection={<IconEye aria-hidden size="0.875rem" />}
          onClick={show}
        >
          Show Password
        </Button>
      ) : (
        <>
          <Text size="sm" className={classes.secret}>
            {shown}
          </Text>
          <Tooltip label="Hide Password" openDelay={400}>
            <ActionIcon
              variant="subtle"
              color="gray"
              aria-label="Hide Password"
              onClick={() => {
                setShown(null);
              }}
            >
              <IconEyeOff aria-hidden size="1rem" stroke={1.75} />
            </ActionIcon>
          </Tooltip>
        </>
      )}
      <CopyButton label="Copy Password" value={() => shown ?? revealPassword(id, version)} secret />
      {failed !== null && (
        <Text size="xs" c="red">
          {failed}
        </Text>
      )}
    </Group>
  );
}

/**
 * The current code, masked until shown; while shown it follows the clock, and
 * hides again after 30 seconds or when the tab is hidden.
 */
function OneTimeValue({ id, version }: { id: string; version?: number }) {
  const [code, setCode] = useState<OneTimeCode | null>(null);
  const [shown, setShown] = useState(false);
  const [left, setLeft] = useState(0);
  const [failed, setFailed] = useState<string | null>(null);
  useAutoHide(shown, () => {
    setShown(false);
    setCode(null);
  });

  const load = useCallback(
    () =>
      oneTimeCode(id, version).then(
      (c) => {
        setFailed(null);
        setCode(c);
        setLeft(c.seconds_remaining);
        return c.code;
      },
      (e: unknown) => {
        setFailed(e instanceof Error ? e.message : "The code could not be shown.");
        throw e;
      },
    ),
    [id, version],
  );

  // While shown: count down, and fetch the next code when this one runs out.
  useEffect(() => {
    if (!shown || code === null) return;
    const deadline = Date.now() + code.seconds_remaining * 1000;
    const tick = window.setInterval(() => {
      setLeft(Math.ceil((deadline - Date.now()) / 1000));
    }, 1000);
    const next = window.setTimeout(() => {
      load().catch(() => undefined);
    }, code.seconds_remaining * 1000 + 250);
    return () => {
      window.clearInterval(tick);
      window.clearTimeout(next);
    };
  }, [shown, code, load]);

  const digits = code?.code ?? "";
  return (
    <Group gap="xs" wrap="nowrap">
      {shown && digits !== "" && (
        <Text size="sm" className={classes.secret}>
          {`${digits.slice(0, 3)} ${digits.slice(3)}`}
        </Text>
      )}
      {shown && code !== null && (
        <Tooltip label={`Changes in ${String(Math.max(0, left))} seconds`} openDelay={400}>
          <RingProgress
            size={28}
            thickness={3}
            roundCaps
            aria-label={`Changes in ${String(Math.max(0, left))} seconds`}
            sections={[
              {
                value: (Math.max(0, left) / code.period) * 100,
                color: left <= 5 ? "red" : "teal",
              },
            ]}
          />
        </Tooltip>
      )}
      {shown ? (
        <Tooltip label="Hide OTP" openDelay={400}>
          <ActionIcon
            variant="subtle"
            color="gray"
            aria-label="Hide OTP"
            onClick={() => {
              setShown(false);
              setCode(null);
            }}
          >
            <IconEyeOff aria-hidden size="1rem" stroke={1.75} />
          </ActionIcon>
        </Tooltip>
      ) : (
        <Button
          variant="default"
          size="compact-sm"
          leftSection={<IconEye aria-hidden size="0.875rem" />}
          onClick={() => {
            load().then(
              () => {
                setShown(true);
              },
              () => undefined,
            );
          }}
        >
          Show OTP
        </Button>
      )}
      <CopyButton
        label="Copy OTP"
        secret
        value={() => (shown && code !== null && left > 1 ? code.code : load())}
      />
      {failed !== null && (
        <Text size="xs" c="red">
          {failed}
        </Text>
      )}
    </Group>
  );
}
