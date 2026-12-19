// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Group,
  Select,
  Stack,
  Text,
  TextInput,
  Textarea,
  Title,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { ApiProblem } from "../api/problem";
import { PermissionChecklist } from "./PermissionChecklist";
import { BUILT_IN_ROLES, GRANTABLE, type BuiltInRoleKey } from "./roles";
import {
  useCreateRole,
  useUpdateRole,
  type CustomRole,
  type Roles,
} from "./rolesQueries";

const STARTS: readonly Exclude<BuiltInRoleKey, "admin">[] = [
  "manager",
  "editor",
  "creator",
  "read_only",
];

interface Props {
  /** The role to edit, or `null` to create one. */
  role: CustomRole | null;
  /** The built-in roles, to start a new role from one. */
  builtIn: Roles["built_in"];
  /** After saving or cancelling. */
  onDone: () => void;
}

/** A custom role's name, description and permissions. */
export function RoleForm({ role, builtIn, onDone }: Props) {
  const isNew = role === null;
  const create = useCreateRole();
  const update = useUpdateRole();
  const mutation = isNew ? create : update;

  const form = useForm({
    mode: "controlled",
    initialValues: {
      name: role?.name ?? "",
      description: role?.description ?? "",
      permissions: role?.permissions ?? [],
    },
    validate: {
      name: (v) => (v.trim() === "" ? "Enter a name." : null),
    },
  });

  const startFrom = (key: string | null) => {
    const found = builtIn.find((r) => r.role === key);
    if (found !== undefined) {
      form.setFieldValue(
        "permissions",
        found.permissions.filter((p) => GRANTABLE.includes(p)),
      );
    }
  };

  const submit = form.onSubmit((values) => {
    const body = {
      name: values.name.trim(),
      description: values.description.trim(),
      permissions: values.permissions,
    };
    const onError = (error: Error) => {
      if (error instanceof ApiProblem && error.code === "name_taken") {
        form.setFieldError("name", "Another role already has this name.");
      }
    };
    if (isNew) {
      create.mutate(body, { onSuccess: onDone, onError });
    } else {
      update.mutate({ id: role.id, body }, { onSuccess: onDone, onError });
    }
  });

  const failed =
    mutation.error !== null &&
    !(
      mutation.error instanceof ApiProblem &&
      mutation.error.code === "name_taken"
    );

  return (
    <form onSubmit={submit} noValidate>
      <Stack gap="lg">
        {failed && (
          <Alert
            color="red"
            variant="light"
            icon={<IconAlertCircle aria-hidden />}
            maw="40rem"
          >
            {mutation.error.message}
          </Alert>
        )}
        <Stack gap="md" maw="40rem">
          <TextInput
            label="Name"
            key={form.key("name")}
            {...form.getInputProps("name")}
          />
          <Textarea
            label="Description"
            autosize
            minRows={2}
            key={form.key("description")}
            {...form.getInputProps("description")}
          />
          {isNew && (
            <Select
              label="Start From"
              description="Copies a built-in role's permissions; change them below."
              placeholder="Nothing selected"
              data={STARTS.map((value) => ({
                value,
                label: BUILT_IN_ROLES[value].label,
              }))}
              onChange={startFrom}
              clearable
            />
          )}
        </Stack>
        <Stack gap="xs">
          <Title order={2} size="h4">
            Permissions
          </Title>
          <Text size="sm" c="dimmed">
            Everyone can view the organizations they can access. Choose what
            else this role allows.
          </Text>
        </Stack>
        <PermissionChecklist
          value={form.getValues().permissions}
          onChange={(value) => {
            form.setFieldValue("permissions", value);
          }}
        />
        <Group justify="flex-end" gap="sm">
          <Button variant="default" onClick={onDone}>
            Cancel
          </Button>
          <Button type="submit" loading={mutation.isPending}>
            {isNew ? "Create Role" : "Save"}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
