// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Autocomplete,
  Button,
  Checkbox,
  Group,
  Paper,
  PasswordInput,
  Select,
  Stack,
  Text,
  TextInput,
  Textarea,
  Title,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle, IconRefresh } from "@tabler/icons-react";
import { ApiProblem } from "../api/problem";
import { passwordStrength } from "./passwordStrength";
import {
  useCreatePassword,
  useUpdatePassword,
  type Folder,
  type PasswordDetail,
} from "./queries";
import { StrengthMeter } from "./StrengthMeter";

const GENERATED_LENGTH = 20;
const GENERATED_CHARS =
  "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_=+?";

/** A random password from the browser's secure generator. */
export function generatePassword(length = GENERATED_LENGTH): string {
  const out: string[] = [];
  const buf = new Uint32Array(1);
  // Rejection sampling: no character is more likely than another.
  const limit = Math.floor(0x1_0000_0000 / GENERATED_CHARS.length) * GENERATED_CHARS.length;
  while (out.length < length) {
    crypto.getRandomValues(buf);
    const n = buf[0] ?? 0;
    if (n < limit) out.push(GENERATED_CHARS.charAt(n % GENERATED_CHARS.length));
  }
  return out.join("");
}

/** The form's sections, each a titled panel like the password page's. */
function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <Paper withBorder p="md">
      <Stack gap="md">
        <Title order={2} size="h5">
          {title}
        </Title>
        {children}
      </Stack>
    </Paper>
  );
}

interface Props {
  /** The organization's short id. */
  organization: string;
  /** The password to edit, or `null` for a new one. */
  password: PasswordDetail | null;
  folders: readonly Folder[];
  categories: readonly string[];
  /** The folder a new password starts in. */
  initialFolder?: string | null;
  onDone: (saved: PasswordDetail | null) => void;
}

/** New password, or edit one. */
export function PasswordForm({
  organization,
  password,
  folders,
  categories,
  initialFolder = null,
  onDone,
}: Props) {
  const isNew = password === null;
  const create = useCreatePassword(organization);
  const update = useUpdatePassword();
  const mutation = isNew ? create : update;

  const form = useForm({
    mode: "controlled",
    initialValues: {
      name: password?.name ?? "",
      folder_id: password?.folder_id ?? initialFolder ?? null,
      category: password?.category ?? "",
      username: password?.username ?? "",
      password: "",
      remove_password: false,
      url: password?.url ?? "",
      otp_secret: "",
      remove_otp: false,
      notes: password?.notes ?? "",
    },
    validate: {
      name: (v) => (v.trim() === "" ? "Enter a name." : null),
      url: (v) =>
        /^\s*(javascript|data|vbscript|file):/i.test(v) ? "Enter a web address." : null,
    },
  });
  const v = form.getValues();

  const submit = form.onSubmit((values) => {
    const onError = (e: Error) => {
      if (!(e instanceof ApiProblem)) return;
      const field = /^(\w+):/.exec(e.message)?.[1];
      if (field === "otp_secret" || field === "url" || field === "password") {
        const message = e.message.slice(field.length + 1).trim();
        form.setFieldError(field, message.charAt(0).toUpperCase() + message.slice(1));
      }
    };
    const fields = {
      name: values.name.trim(),
      folder_id: values.folder_id,
      category: values.category.trim(),
      username: values.username,
      url: values.url.trim(),
      notes: values.notes,
    };
    if (isNew) {
      create.mutate(
        {
          ...fields,
          password: values.password === "" ? null : values.password,
          otp_secret: values.otp_secret.trim() === "" ? null : values.otp_secret.trim(),
        },
        { onSuccess: onDone, onError },
      );
      return;
    }
    const body: Parameters<typeof update.mutate>[0]["body"] = { ...fields };
    if (values.remove_password) body.password = "";
    else if (values.password !== "") body.password = values.password;
    if (values.remove_otp) body.otp_secret = "";
    else if (values.otp_secret.trim() !== "") body.otp_secret = values.otp_secret.trim();
    update.mutate({ id: password.id, body }, { onSuccess: onDone, onError });
  });

  const fieldError =
    mutation.error instanceof ApiProblem && /^(otp_secret|url|password):/.test(mutation.error.message);

  return (
    <form onSubmit={submit} noValidate>
      <Stack gap="md" maw="48rem">
        {mutation.error !== null && !fieldError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {mutation.error.message}
          </Alert>
        )}
        <Section title="Details">
          <TextInput
            label="Name"
            withAsterisk
            data-autofocus
            key={form.key("name")}
            {...form.getInputProps("name")}
          />
          <Group grow align="flex-start">
            <Select
              label="Folder"
              placeholder="No folder"
              data={folders.map((f) => ({ value: f.id, label: f.name }))}
              clearable
              searchable
              nothingFoundMessage="No such folder"
              key={form.key("folder_id")}
              {...form.getInputProps("folder_id")}
            />
            <Autocomplete
              label="Category"
              placeholder="Such as Network or Email"
              data={[...categories]}
              key={form.key("category")}
              {...form.getInputProps("category")}
            />
          </Group>
        </Section>

        <Section title="Credentials">
          <TextInput
            label="Username"
            autoComplete="off"
            key={form.key("username")}
            {...form.getInputProps("username")}
          />
          <Stack gap="xs">
            <Group gap="xs" align="flex-end" wrap="nowrap">
              <PasswordInput
                label="Password"
                description={
                  isNew || !password.has_password
                    ? undefined
                    : "Leave blank to keep the current password."
                }
                autoComplete="new-password"
                disabled={v.remove_password}
                style={{ flex: 1 }}
                key={form.key("password")}
                {...form.getInputProps("password")}
              />
              <Button
                variant="default"
                leftSection={<IconRefresh aria-hidden size="1rem" />}
                disabled={v.remove_password}
                onClick={() => {
                  form.setFieldValue("password", generatePassword());
                }}
              >
                Generate
              </Button>
            </Group>
            {v.password !== "" && !v.remove_password && (
              <StrengthMeter score={passwordStrength(v.password)} />
            )}
            {!isNew && password.has_password && (
              <Checkbox
                label="Remove the stored password"
                key={form.key("remove_password")}
                {...form.getInputProps("remove_password", { type: "checkbox" })}
              />
            )}
          </Stack>
          <TextInput
            label="URL"
            placeholder="https://portal.example.com"
            key={form.key("url")}
            {...form.getInputProps("url")}
          />
          <Stack gap="xs">
            <PasswordInput
              label="One-Time Password"
              description={
                !isNew && password.has_otp
                  ? "A secret is stored. Enter a new one to replace it, or leave blank to keep it."
                  : "The setup key (base32) or otpauth:// link a service shows when you turn on its authenticator app."
              }
              autoComplete="off"
              disabled={v.remove_otp}
              key={form.key("otp_secret")}
              {...form.getInputProps("otp_secret")}
            />
            {!isNew && password.has_otp && (
              <Checkbox
                label="Remove the one-time password"
                key={form.key("remove_otp")}
                {...form.getInputProps("remove_otp", { type: "checkbox" })}
              />
            )}
          </Stack>
        </Section>

        <Section title="Notes">
          <Textarea
            aria-label="Notes"
            autosize
            minRows={4}
            maxRows={16}
            key={form.key("notes")}
            {...form.getInputProps("notes")}
          />
          <Text size="xs" c="dimmed">
            Shown on the password&rsquo;s page.
          </Text>
        </Section>

        <Group justify="flex-end" gap="sm">
          <Button
            variant="default"
            onClick={() => {
              onDone(null);
            }}
          >
            Cancel
          </Button>
          <Button type="submit" loading={mutation.isPending}>
            {isNew ? "Create Password" : "Save"}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
