// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Center,
  Checkbox,
  Group,
  Loader,
  NumberInput,
  Paper,
  Stack,
  Switch,
  Tabs,
  Text,
  Title,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import {
  IconAlertCircle,
  IconCheck,
  IconMail,
  IconPalette,
  IconShieldLock,
} from "@tabler/icons-react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { RequirePermission, useCurrentUser } from "../auth/guards";
import { MIN_LENGTH_RANGE, describePolicy } from "../auth/passwordPolicy";
import { sessionQueryOptions } from "../auth/session";
import { usePageTitle } from "../components/usePageTitle";
import { BrandingTab } from "./BrandingTab";
import { EmailTab } from "./EmailTab";
import {
  securitySettingsQueryOptions,
  useUpdateSecuritySettings,
  type SecuritySettings,
} from "./settings";

/** Admin / Settings: instance settings, one tab per area. */
export function SettingsPage() {
  return (
    <RequirePermission permission="settings.manage">
      <Settings />
    </RequirePermission>
  );
}

function Settings() {
  usePageTitle("Settings");
  return (
    <Stack gap="md">
      <Title order={1}>Settings</Title>
      <Tabs defaultValue="branding" keepMounted={false}>
        <Tabs.List>
          <Tabs.Tab
            value="branding"
            leftSection={<IconPalette size="1rem" aria-hidden />}
          >
            Branding
          </Tabs.Tab>
          <Tabs.Tab
            value="security"
            leftSection={<IconShieldLock size="1rem" aria-hidden />}
          >
            Security
          </Tabs.Tab>
          <Tabs.Tab
            value="email"
            leftSection={<IconMail size="1rem" aria-hidden />}
          >
            Email
          </Tabs.Tab>
        </Tabs.List>
        <Tabs.Panel value="branding" pt="md">
          <BrandingTab />
        </Tabs.Panel>
        <Tabs.Panel value="security" pt="md">
          <SecurityTab />
        </Tabs.Panel>
        <Tabs.Panel value="email" pt="md">
          <EmailTab />
        </Tabs.Panel>
      </Tabs>
    </Stack>
  );
}

function SecurityTab() {
  const settings = useQuery(securitySettingsQueryOptions);
  if (settings.isPending) {
    return (
      <Center py="xl" maw="40rem">
        <Loader size="sm" aria-label="Loading" />
      </Center>
    );
  }
  if (settings.isError) {
    return (
      <Alert
        color="red"
        variant="light"
        icon={<IconAlertCircle aria-hidden />}
        maw="40rem"
      >
        The settings could not be loaded. {settings.error.message}
      </Alert>
    );
  }
  return <SecurityForm saved={settings.data} />;
}

/** As the server allows: five minutes to the 12-hour session lifetime. */
const IDLE_RANGE = { min: 5, max: 720 } as const;

function SecurityForm({ saved }: { saved: SecuritySettings }) {
  const me = useCurrentUser();
  const update = useUpdateSecuritySettings();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [justSaved, setJustSaved] = useState(false);

  const form = useForm<SecuritySettings>({
    mode: "controlled",
    initialValues: saved,
    validate: {
      password_policy: {
        min_length: (v) =>
          Number.isInteger(v) &&
          v >= MIN_LENGTH_RANGE.min &&
          v <= MIN_LENGTH_RANGE.max
            ? null
            : `Enter a number from ${String(MIN_LENGTH_RANGE.min)} to ${String(MIN_LENGTH_RANGE.max)}.`,
      },
      idle_timeout_minutes: (v) =>
        Number.isInteger(v) && v >= IDLE_RANGE.min && v <= IDLE_RANGE.max
          ? null
          : `Enter a number from ${String(IDLE_RANGE.min)} to ${String(IDLE_RANGE.max)}.`,
    },
    onValuesChange: () => {
      setJustSaved(false);
    },
  });
  const values = form.getValues();
  const policyKey = (k: keyof SecuritySettings["password_policy"]) =>
    `password_policy.${k}`;

  const submit = form.onSubmit((v) => {
    update.mutate(v, {
      onSuccess: (s) => {
        form.setInitialValues(s);
        form.setValues(s);
        setJustSaved(true);
        // Requiring MFA applies to whoever saved it, too.
        if (
          queryClient.getQueryData(sessionQueryOptions.queryKey)
            ?.mfa_enrollment_required
        ) {
          void navigate({
            to: "/login",
            search: { redirect: "/admin/settings" },
            replace: true,
          });
        }
      },
    });
  });

  return (
    <form onSubmit={submit} noValidate>
      <Stack gap="md" maw="40rem">
        {update.isError && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {update.error.message}
          </Alert>
        )}

        <Paper withBorder p="md">
          <Stack gap="sm">
            <Title order={2} size="h4">
              Two-Factor Authentication
            </Title>
            <Switch
              label="Require two-factor authentication for all users"
              description="Users without an authenticator app set one up the next time they sign in, and can do nothing else until they have. Users cannot turn it off while this is on."
              key={form.key("require_mfa")}
              {...form.getInputProps("require_mfa", { type: "checkbox" })}
            />
            {values.require_mfa && !saved.require_mfa && !me.mfa_enabled && (
              <Alert
                color="yellow"
                variant="light"
                icon={<IconAlertCircle aria-hidden />}
              >
                You have not set up two-factor authentication yourself. After
                saving, you will set it up before you can continue.
              </Alert>
            )}
          </Stack>
        </Paper>

        <Paper withBorder p="md">
          <Stack gap="sm">
            <Title order={2} size="h4">
              Password Requirements
            </Title>
            <Text size="sm" c="dimmed">
              For passwords set from now on; existing passwords keep working.
            </Text>
            <NumberInput
              label="Minimum Length"
              description={`From ${String(MIN_LENGTH_RANGE.min)} to ${String(MIN_LENGTH_RANGE.max)} characters.`}
              min={MIN_LENGTH_RANGE.min}
              max={MIN_LENGTH_RANGE.max}
              allowDecimal={false}
              allowNegative={false}
              clampBehavior="none"
              maw="12rem"
              key={form.key(policyKey("min_length"))}
              {...form.getInputProps(policyKey("min_length"))}
            />
            <Stack gap="xs">
              <Checkbox
                label="Require an uppercase letter (A–Z)"
                key={form.key(policyKey("require_uppercase"))}
                {...form.getInputProps(policyKey("require_uppercase"), {
                  type: "checkbox",
                })}
              />
              <Checkbox
                label="Require a lowercase letter (a–z)"
                key={form.key(policyKey("require_lowercase"))}
                {...form.getInputProps(policyKey("require_lowercase"), {
                  type: "checkbox",
                })}
              />
              <Checkbox
                label="Require a digit (0–9)"
                key={form.key(policyKey("require_digit"))}
                {...form.getInputProps(policyKey("require_digit"), {
                  type: "checkbox",
                })}
              />
              <Checkbox
                label="Require a symbol, such as ! or #"
                key={form.key(policyKey("require_symbol"))}
                {...form.getInputProps(policyKey("require_symbol"), {
                  type: "checkbox",
                })}
              />
            </Stack>
            {Number.isInteger(values.password_policy.min_length) && (
              <Text size="sm">
                New passwords: {describePolicy(values.password_policy)}
              </Text>
            )}
          </Stack>
        </Paper>

        <Paper withBorder p="md">
          <Stack gap="sm">
            <Title order={2} size="h4">
              Sessions
            </Title>
            <NumberInput
              label="Idle Timeout"
              description={`Minutes without activity after which a user is signed out, from ${String(IDLE_RANGE.min)} to ${String(IDLE_RANGE.max)}. Sessions end after 12 hours regardless.`}
              min={IDLE_RANGE.min}
              max={IDLE_RANGE.max}
              allowDecimal={false}
              allowNegative={false}
              clampBehavior="none"
              maw="12rem"
              key={form.key("idle_timeout_minutes")}
              {...form.getInputProps("idle_timeout_minutes")}
            />
          </Stack>
        </Paper>

        <Group gap="sm">
          <Button
            type="submit"
            loading={update.isPending}
            disabled={!form.isDirty()}
          >
            Save
          </Button>
          <Button
            variant="default"
            disabled={!form.isDirty() || update.isPending}
            onClick={() => {
              // Back to the settings as saved.
              form.reset();
              update.reset();
            }}
          >
            Cancel
          </Button>
          {justSaved && (
            <Group gap={4} c="teal">
              <IconCheck size="1rem" aria-hidden />
              <Text size="sm">Saved</Text>
            </Group>
          )}
        </Group>
      </Stack>
    </form>
  );
}
