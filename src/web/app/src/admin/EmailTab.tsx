// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Center,
  Group,
  Loader,
  NumberInput,
  Paper,
  PasswordInput,
  Select,
  Stack,
  Switch,
  Text,
  TextInput,
  Title,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle, IconCheck, IconSend } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useCurrentUser } from "../auth/guards";
import {
  emailSettingsQueryOptions,
  useSendTestEmail,
  useUpdateEmailSettings,
  type EmailSettings,
} from "../branding/queries";

type Security = EmailSettings["security"];
type Auth = EmailSettings["auth"];

const SECURITY: { value: Security; label: string }[] = [
  { value: "starttls", label: "STARTTLS" },
  { value: "tls", label: "SSL/TLS" },
  { value: "none", label: "None (unencrypted)" },
];

/** The usual port for each kind of connection. */
const PORTS: Record<Security, number> = { starttls: 587, tls: 465, none: 25 };

const AUTH: { value: Auth; label: string }[] = [
  { value: "password", label: "Username and password" },
  { value: "none", label: "None" },
];

interface Values {
  enabled: boolean;
  host: string;
  port: number | string;
  security: Security;
  auth: Auth;
  username: string;
  /** A new password; empty keeps the saved one. */
  password: string;
  from_address: string;
  from_name: string;
}

const valuesOf = (s: EmailSettings): Values => ({
  enabled: s.enabled,
  host: s.host,
  port: s.port,
  security: s.security,
  auth: s.auth,
  username: s.username,
  password: "",
  from_address: s.from_address,
  from_name: s.from_name,
});

const EMAIL = /^[^\s@]+@[^\s@]+$/;

/** Settings / Email: the SMTP server Papyrus sends through. */
export function EmailTab() {
  const settings = useQuery(emailSettingsQueryOptions);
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
  return <EmailForm saved={settings.data} />;
}

function EmailForm({ saved }: { saved: EmailSettings }) {
  const update = useUpdateEmailSettings();
  const [justSaved, setJustSaved] = useState(false);
  const [passwordSet, setPasswordSet] = useState(saved.password_set);
  const form = useForm<Values>({
    mode: "controlled",
    initialValues: valuesOf(saved),
    validate: (v) => {
      const on = v.enabled;
      const errors: Partial<Record<keyof Values, string>> = {};
      if (on && v.host.trim() === "")
        errors.host = "Enter the mail server's host name.";
      const port = Number(v.port);
      if (!Number.isInteger(port) || port < 1 || port > 65535) {
        errors.port = "Enter a port from 1 to 65535.";
      }
      if (v.from_address.trim() !== "" && !EMAIL.test(v.from_address.trim())) {
        errors.from_address = "Enter an email address.";
      } else if (on && v.from_address.trim() === "") {
        errors.from_address = "Enter the address mail is sent from.";
      }
      if (on && v.auth === "password") {
        if (v.username.trim() === "")
          errors.username = "Enter the username to sign in with.";
        if (!passwordSet && v.password === "")
          errors.password = "Enter the password.";
      }
      return errors;
    },
    onValuesChange: () => {
      setJustSaved(false);
    },
  });
  const values = form.getValues();

  const submit = form.onSubmit((v) => {
    update.mutate(
      {
        enabled: v.enabled,
        host: v.host.trim(),
        port: Number(v.port),
        security: v.security,
        auth: v.auth,
        username: v.username.trim(),
        password: v.password === "" ? null : v.password,
        from_address: v.from_address.trim(),
        from_name: v.from_name.trim(),
      },
      {
        onSuccess: (s) => {
          form.setInitialValues(valuesOf(s));
          form.setValues(valuesOf(s));
          setPasswordSet(s.password_set);
          setJustSaved(true);
        },
      },
    );
  });

  return (
    <Stack gap="md" maw="40rem">
      <form onSubmit={submit} noValidate>
        <Stack gap="md">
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
            <Switch
              label="Send email"
              description="Password resets and notifications are sent through the SMTP server below. Off, Papyrus sends no email."
              key={form.key("enabled")}
              {...form.getInputProps("enabled", { type: "checkbox" })}
            />
          </Paper>

          <Paper withBorder p="md">
            <Stack gap="sm">
              <Title order={2} size="h4">
                SMTP Server
              </Title>
              <Group gap="sm" align="flex-start" wrap="nowrap">
                <TextInput
                  label="Host"
                  placeholder="smtp.example.com"
                  style={{ flex: 1 }}
                  key={form.key("host")}
                  {...form.getInputProps("host")}
                />
                <NumberInput
                  label="Port"
                  min={1}
                  max={65535}
                  allowDecimal={false}
                  allowNegative={false}
                  hideControls
                  w="7rem"
                  key={form.key("port")}
                  {...form.getInputProps("port")}
                />
              </Group>
              <Select
                label="Security"
                description="STARTTLS on port 587 suits most servers; SSL/TLS uses port 465."
                data={SECURITY}
                allowDeselect={false}
                maw="20rem"
                key={form.key("security")}
                {...form.getInputProps("security")}
                onChange={(v) => {
                  if (v === null) return;
                  const next = v as Security;
                  // Moving between the usual ports follows along; a port of one's own stays.
                  if (Object.values(PORTS).includes(Number(values.port))) {
                    form.setFieldValue("port", PORTS[next]);
                  }
                  form.setFieldValue("security", next);
                }}
              />
            </Stack>
          </Paper>

          <Paper withBorder p="md">
            <Stack gap="sm">
              <Title order={2} size="h4">
                Authentication
              </Title>
              <Select
                label="Sign In"
                data={AUTH}
                allowDeselect={false}
                maw="20rem"
                key={form.key("auth")}
                {...form.getInputProps("auth")}
              />
              {values.auth === "password" && (
                <>
                  <TextInput
                    label="Username"
                    placeholder="papyrus@example.com"
                    autoComplete="off"
                    key={form.key("username")}
                    {...form.getInputProps("username")}
                  />
                  <PasswordInput
                    label="Password"
                    description={
                      passwordSet
                        ? "A password is saved. Leave this empty to keep it."
                        : "Stored encrypted; it is never shown again."
                    }
                    placeholder={passwordSet ? "••••••••" : undefined}
                    autoComplete="new-password"
                    key={form.key("password")}
                    {...form.getInputProps("password")}
                  />
                </>
              )}
              {values.auth === "none" && (
                <Text size="sm" c="dimmed">
                  For a relay that accepts mail from this server without signing
                  in.
                </Text>
              )}
            </Stack>
          </Paper>

          <Paper withBorder p="md">
            <Stack gap="sm">
              <Title order={2} size="h4">
                Sender
              </Title>
              <TextInput
                label="From Address"
                description="Email is sent from this address. Your mail server must allow it."
                placeholder="papyrus@example.com"
                key={form.key("from_address")}
                {...form.getInputProps("from_address")}
              />
              <TextInput
                label="From Name"
                description="Shown beside the address, such as Papyrus or IT Documentation."
                placeholder="Papyrus"
                key={form.key("from_name")}
                {...form.getInputProps("from_name")}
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

      <TestMessage ready={!form.isDirty() && form.getInitialValues().enabled} />
    </Stack>
  );
}

/** Sends a message with the settings as saved. */
function TestMessage({ ready }: { ready: boolean }) {
  const me = useCurrentUser();
  const send = useSendTestEmail();
  const [to, setTo] = useState(me.email);
  const [sentTo, setSentTo] = useState<string | null>(null);
  return (
    <Paper withBorder p="md">
      <Stack gap="sm">
        <Title order={2} size="h4">
          Test Message
        </Title>
        <Text size="sm" c="dimmed">
          {ready
            ? "Send a message with the saved settings to check they work."
            : "Turn on Send email and save before sending a test message."}
        </Text>
        <Group gap="sm" align="flex-end" wrap="nowrap">
          <TextInput
            label="Send To"
            value={to}
            style={{ flex: 1 }}
            onChange={(e) => {
              setTo(e.currentTarget.value);
              setSentTo(null);
              send.reset();
            }}
          />
          <Button
            leftSection={<IconSend size="1rem" aria-hidden />}
            disabled={!ready || !EMAIL.test(to.trim())}
            loading={send.isPending}
            onClick={() => {
              setSentTo(null);
              send.mutate(to.trim(), {
                onSuccess: () => {
                  setSentTo(to.trim());
                },
              });
            }}
          >
            Send Test Email
          </Button>
        </Group>
        {sentTo !== null && (
          <Alert color="teal" variant="light" icon={<IconCheck aria-hidden />}>
            The mail server accepted the message. Check the inbox of {sentTo}.
          </Alert>
        )}
        {send.isError && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
          >
            {send.error.message}
          </Alert>
        )}
      </Stack>
    </Paper>
  );
}
