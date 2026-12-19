// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Checkbox,
  Group,
  MultiSelect,
  PasswordInput,
  Radio,
  Stack,
  Text,
  TextInput,
  Textarea,
  Tooltip,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import {
  IconAlertCircle,
  IconInfoCircle,
  IconRefresh,
} from "@tabler/icons-react";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import { useCurrentUser } from "../auth/guards";
import { categoryOptions } from "./categories";
import { passwordStrength } from "./passwordStrength";
import {
  accessOptionsQueryOptions,
  addRelated,
  uploadAttachments,
  useCreatePassword,
  useUpdatePassword,
  type PasswordDetail,
} from "./queries";
import { NewPasswordSidebar, type Pending } from "./PasswordSidebar";
import { StrengthMeter } from "./StrengthMeter";

const GENERATED_LENGTH = 20;
const GENERATED_CHARS =
  "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*-_=+?";

/** A random password from the browser's secure generator. */
export function generatePassword(length = GENERATED_LENGTH): string {
  const out: string[] = [];
  const buf = new Uint32Array(1);
  // Rejection sampling: no character is more likely than another.
  const limit =
    Math.floor(0x1_0000_0000 / GENERATED_CHARS.length) * GENERATED_CHARS.length;
  while (out.length < length) {
    crypto.getRandomValues(buf);
    const n = buf[0] ?? 0;
    if (n < limit) out.push(GENERATED_CHARS.charAt(n % GENERATED_CHARS.length));
  }
  return out.join("");
}

interface Props {
  /** The organization's short id. */
  organization: string;
  /** The organization's name, for the Security choices of a new password. */
  organizationName: string;
  /** The password to edit, or `null` for a new one. */
  password: PasswordDetail | null;
  /** The categories this organization's passwords have. */
  categories: readonly string[];
  /** The Admin list of categories, suggested first. */
  standardCategories: readonly string[];
  /** The folder a new password goes in: the one it was created from. */
  initialFolder?: string | null;
  /** The document a new password is embedded in; it is then in no folder. */
  document?: string | null;
  onDone: (saved: PasswordDetail | null) => void;
}

/** New password, or edit one. */
export function PasswordForm({
  organization,
  organizationName,
  password,
  categories,
  standardCategories,
  initialFolder = null,
  document = null,
  onDone,
}: Props) {
  const isNew = password === null;
  const me = useCurrentUser();
  const options = useQuery({
    ...accessOptionsQueryOptions(organization),
    enabled: isNew,
  });
  const mine = isNew || password.created_by === me.id;
  const create = useCreatePassword(organization);
  const update = useUpdatePassword();
  const mutation = isNew ? create : update;
  const queryClient = useQueryClient();
  const [pending, setPending] = useState<Pending>({ files: [], related: [] });
  // A new password once it is saved, while its files and related items are
  // added to it; with `failed` if one of them could not be.
  const [saved, setSaved] = useState<{
    password: PasswordDetail;
    failed?: string;
  } | null>(null);

  /** Adds the held files and related items to the new password. */
  const finish = async (created: PasswordDetail) => {
    setSaved({ password: created });
    const failed: string[] = [];
    try {
      await uploadAttachments(created.id, pending.files);
    } catch (e) {
      failed.push(`The files could not all be attached: ${(e as Error).message}`);
    }
    for (const item of pending.related) {
      try {
        await addRelated(created.id, {
          item_type: item.item_type,
          item_id: item.item_id,
        });
      } catch (e) {
        failed.push(`${item.name} could not be related: ${(e as Error).message}`);
      }
    }
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.passwordAttachments }),
      queryClient.invalidateQueries({ queryKey: queryKeys.passwordRelated }),
    ]);
    if (failed.length === 0) onDone(created);
    else setSaved({ password: created, failed: failed.join(" ") });
  };

  const form = useForm({
    mode: "controlled",
    initialValues: {
      name: password?.name ?? "",
      category: password?.category ?? "",
      username: password?.username ?? "",
      password: "",
      remove_password: false,
      url: password?.url ?? "",
      otp_secret: "",
      remove_otp: false,
      notes: password?.notes ?? "",
      access: password?.access ?? "organization",
      access_user_ids: password?.access_user_ids ?? [],
      access_group_ids: password?.access_group_ids ?? [],
    },
    validate: {
      name: (v) => (v.trim() === "" ? "Enter a name." : null),
      url: (v) =>
        /^\s*(javascript|data|vbscript|file):/i.test(v)
          ? "Enter a web address."
          : null,
    },
  });
  const v = form.getValues();

  const submit = form.onSubmit((values) => {
    const onError = (e: Error) => {
      if (!(e instanceof ApiProblem)) return;
      const field = /^(\w+):/.exec(e.message)?.[1];
      if (field === "otp_secret" || field === "url" || field === "password") {
        const message = e.message.slice(field.length + 1).trim();
        form.setFieldError(
          field,
          message.charAt(0).toUpperCase() + message.slice(1),
        );
      }
    };
    const fields = {
      name: values.name.trim(),
      category: values.category.trim(),
      username: values.username,
      url: values.url.trim(),
      notes: values.notes,
    };
    if (isNew) {
      create.mutate(
        {
          ...fields,
          folder_id: document === null ? initialFolder : null,
          document_id: document,
          access: values.access,
          access_user_ids:
            values.access === "specific" ? values.access_user_ids : [],
          access_group_ids:
            values.access === "specific" ? values.access_group_ids : [],
          password: values.password === "" ? null : values.password,
          otp_secret:
            values.otp_secret.trim() === "" ? null : values.otp_secret.trim(),
        },
        {
          onSuccess: (created) => {
            void finish(created);
          },
          onError,
        },
      );
      return;
    }
    // Access is changed in the sidebar's Security, and the folder by moving
    // the password in the list, not here.
    const body: Parameters<typeof update.mutate>[0]["body"] = { ...fields };
    if (values.remove_password) body.password = "";
    else if (values.password !== "") body.password = values.password;
    if (values.remove_otp) body.otp_secret = "";
    else if (values.otp_secret.trim() !== "")
      body.otp_secret = values.otp_secret.trim();
    update.mutate({ id: password.id, body }, { onSuccess: onDone, onError });
  });

  const fieldError =
    mutation.error instanceof ApiProblem &&
    /^(otp_secret|url|password):/.test(mutation.error.message);

  return (
    <form onSubmit={submit} noValidate>
      <Group align="flex-start" gap="xl" wrap="wrap">
        <Stack gap="md" style={{ flex: "1 1 30rem" }} maw="52rem">
          {saved?.failed !== undefined && (
            <Alert
              color="yellow"
              variant="light"
              icon={<IconAlertCircle aria-hidden />}
            >
              <Stack gap="xs" align="flex-start">
                <span>
                  {saved.password.name} was saved. {saved.failed}
                </span>
                <Button
                  size="compact-sm"
                  variant="default"
                  onClick={() => {
                    onDone(saved.password);
                  }}
                >
                  Open Password
                </Button>
              </Stack>
            </Alert>
          )}
          {mutation.error !== null && !fieldError && (
            <Alert
              color="red"
              variant="light"
              icon={<IconAlertCircle aria-hidden />}
            >
              {mutation.error.message}
            </Alert>
          )}
          <TextInput
            label="Name"
            withAsterisk
            data-autofocus
            key={form.key("name")}
            {...form.getInputProps("name")}
          />
          <Autocomplete
            label="Category"
            placeholder="Search or type a new one"
            data={categoryOptions(standardCategories, categories)}
            key={form.key("category")}
            {...form.getInputProps("category")}
          />
          <TextInput
            label="Username"
            autoComplete="off"
            key={form.key("username")}
            {...form.getInputProps("username")}
          />
          <Stack gap={6}>
            <PasswordInput
              label={
                <Group justify="space-between" wrap="nowrap" w="100%">
                  <span>Password</span>
                  <Button
                    variant="subtle"
                    size="compact-sm"
                    leftSection={<IconRefresh aria-hidden size="0.875rem" />}
                    disabled={v.remove_password}
                    onClick={(e) => {
                      e.preventDefault();
                      form.setFieldValue("password", generatePassword());
                    }}
                  >
                    Generate
                  </Button>
                </Group>
              }
              labelProps={{ style: { display: "block", width: "100%" } }}
              description={
                isNew || !password.has_password
                  ? undefined
                  : "Leave blank to keep the current password."
              }
              autoComplete="new-password"
              disabled={v.remove_password}
              key={form.key("password")}
              {...form.getInputProps("password")}
            />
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
          <Stack gap={6}>
            <PasswordInput
              label="One-Time Password"
              placeholder="Enter the text-based secret key"
              description={
                !isNew && password.has_otp
                  ? "A secret is stored. Enter a new one to replace it, or leave blank to keep it."
                  : "The setup key (base32) or otpauth:// link a service shows when you turn on an authenticator app."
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
          <TextInput
            label="URL"
            placeholder="https://portal.example.com"
            key={form.key("url")}
            {...form.getInputProps("url")}
          />
          <Textarea
            label="Notes"
            autosize
            minRows={4}
            maxRows={16}
            key={form.key("notes")}
            {...form.getInputProps("notes")}
          />
          <Group gap="sm">
            <Button
              variant="default"
              onClick={() => {
                onDone(null);
              }}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              loading={mutation.isPending || (saved !== null && saved.failed === undefined)}
              // Saved already: saving again would make a second one.
              disabled={saved !== null}
            >
              Save
            </Button>
          </Group>
        </Stack>

        {isNew && (
          <NewPasswordSidebar
            organization={organization}
            pending={pending}
            onChange={setPending}
            security={
              <Stack gap="md">
                <Radio.Group
                  aria-label="Who can access this password"
                  key={form.key("access")}
                  {...form.getInputProps("access")}
                >
                  <Stack gap="sm">
                    <Radio
                      value="organization"
                      label={
                        <>
                          All users with access to{" "}
                          <strong>{organizationName}</strong> can access this
                          password
                        </>
                      }
                    />
                    <Radio
                      value="specific"
                      label="Specific groups and/or users can access this password"
                    />
                    <Radio
                      value="private"
                      label={
                        <Group gap={6} wrap="nowrap">
                          <span>
                            {mine ? "Only me" : "Only the user who created it"}
                          </span>
                          <Tooltip
                            label="Administrators can see every password in the organizations they access."
                            multiline
                            w="16rem"
                          >
                            <Box
                              component="span"
                              c="dimmed"
                              display="inline-flex"
                              aria-label="About Only me"
                            >
                              <IconInfoCircle aria-hidden size="1rem" />
                            </Box>
                          </Tooltip>
                        </Group>
                      }
                    />
                  </Stack>
                </Radio.Group>
                {v.access === "specific" && (
                  <Stack gap="sm">
                    {options.error !== null && (
                      <Alert
                        color="red"
                        variant="light"
                        icon={<IconAlertCircle aria-hidden />}
                      >
                        The users and groups could not be loaded.{" "}
                        {options.error.message}
                      </Alert>
                    )}
                    <MultiSelect
                      label="Groups"
                      placeholder="Search groups"
                      data={(options.data?.groups ?? []).map((g) => ({
                        value: g.id,
                        label: g.name,
                      }))}
                      searchable
                      clearable
                      nothingFoundMessage="No such group"
                      key={form.key("access_group_ids")}
                      {...form.getInputProps("access_group_ids")}
                    />
                    <MultiSelect
                      label="Users"
                      placeholder="Search users"
                      data={(options.data?.users ?? []).map((u) => ({
                        value: u.id,
                        label:
                          u.name === ""
                            ? (u.email ?? u.id)
                            : `${u.name} (${u.email ?? ""})`,
                      }))}
                      searchable
                      clearable
                      nothingFoundMessage="No such user"
                      key={form.key("access_user_ids")}
                      {...form.getInputProps("access_user_ids")}
                    />
                    <Text size="xs" c="dimmed">
                      You{mine ? "" : ", its creator"} and administrators can
                      always see it.
                    </Text>
                  </Stack>
                )}
              </Stack>
            }
          />
        )}
      </Group>
    </form>
  );
}
