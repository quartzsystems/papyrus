// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Group,
  PasswordInput,
  Select,
  Stack,
  TextInput,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { useCurrentUser } from "../auth/guards";
import type { User } from "../auth/session";
import { ApiProblem } from "../api/problem";
import { ROLE_LABELS } from "./roles";
import { useCreateUser, useUpdateUser } from "./users";

const MIN_PASSWORD = 12;
const EMAIL = /^[^\s@]+@[^\s@]+$/;

interface Props {
  /** The user to edit, or `null` to create one. */
  user: User | null;
  /** After saving or cancelling. */
  onDone: () => void;
}

/** New user, or edit one: name, email address, role and (new only) password. */
export function UserForm({ user, onDone }: Props) {
  const me = useCurrentUser();
  const isNew = user === null;
  const isMe = user?.id === me.id;
  const create = useCreateUser();
  const update = useUpdateUser();
  const mutation = isNew ? create : update;

  const form = useForm({
    mode: "controlled",
    initialValues: {
      first_name: user?.first_name ?? "",
      last_name: user?.last_name ?? "",
      email: user?.email ?? "",
      role: user?.role ?? "member",
      password: "",
    },
    validate: {
      first_name: (v) => (v.trim() === "" ? "Enter a first name." : null),
      email: (v) => (EMAIL.test(v.trim()) ? null : "Enter a valid email address."),
      password: (v) =>
        isNew && v.length < MIN_PASSWORD
          ? `Use at least ${String(MIN_PASSWORD)} characters.`
          : null,
    },
  });

  const submit = form.onSubmit((values) => {
    const fields = {
      first_name: values.first_name.trim(),
      last_name: values.last_name.trim(),
      email: values.email.trim(),
      role: values.role,
    };
    const onError = (error: Error) => {
      if (error instanceof ApiProblem && error.code === "email_taken") {
        form.setFieldError("email", "Another user already has this email address.");
      }
    };
    if (isNew) {
      create.mutate({ ...fields, password: values.password }, { onSuccess: onDone, onError });
    } else {
      update.mutate({ id: user.id, body: fields }, { onSuccess: onDone, onError });
    }
  });

  const failed =
    mutation.error !== null &&
    !(mutation.error instanceof ApiProblem && mutation.error.code === "email_taken");

  return (
    <form onSubmit={submit} noValidate>
      <Stack gap="md" maw="40rem">
        {failed && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {mutation.error.message}
          </Alert>
        )}
        <Group grow align="flex-start">
          <TextInput
            label="First Name"
            key={form.key("first_name")}
            {...form.getInputProps("first_name")}
          />
          <TextInput label="Last Name" key={form.key("last_name")} {...form.getInputProps("last_name")} />
        </Group>
        <TextInput label="Email" type="email" key={form.key("email")} {...form.getInputProps("email")} />
        <Select
          label="Role"
          data={(["admin", "member"] as const).map((value) => ({ value, label: ROLE_LABELS[value] }))}
          allowDeselect={false}
          disabled={isMe}
          description={isMe ? "You cannot change your own role." : undefined}
          key={form.key("role")}
          {...form.getInputProps("role")}
        />
        {isNew && (
          <PasswordInput
            label="Password"
            description="They sign in with it; tell them in person or over a secure channel."
            autoComplete="new-password"
            key={form.key("password")}
            {...form.getInputProps("password")}
          />
        )}
        <Group justify="flex-end" gap="sm">
          <Button variant="default" onClick={onDone}>
            Cancel
          </Button>
          <Button type="submit" loading={mutation.isPending}>
            {isNew ? "Create User" : "Save"}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
