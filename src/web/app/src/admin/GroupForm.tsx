// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Checkbox,
  Group,
  MultiSelect,
  Stack,
  TextInput,
  Textarea,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { ApiProblem } from "../api/problem";
import { useAllOrganizations } from "../auth/guards";
import type { User } from "../auth/session";
import {
  useCreateGroup,
  useUpdateGroup,
  type Group as UserGroup,
} from "./groupsQueries";
import { organizationOptions, userOptions } from "./options";
import type { Organization } from "./organizationsQuery";

interface Props {
  /** The group to edit, or `null` to create one. */
  group: UserGroup | null;
  users: readonly User[];
  organizations: readonly Organization[];
  /** After saving or cancelling. */
  onDone: () => void;
}

/** A group's name, description, members and organizations. */
export function GroupForm({ group, users, organizations, onDone }: Props) {
  const isNew = group === null;
  const allOrganizations = useAllOrganizations();
  const create = useCreateGroup();
  const update = useUpdateGroup();
  const mutation = isNew ? create : update;

  const form = useForm({
    mode: "controlled",
    initialValues: {
      name: group?.name ?? "",
      description: group?.description ?? "",
      member_ids: group?.member_ids ?? [],
      organization_ids: group?.organization_ids ?? [],
      auto_add_organizations: group?.auto_add_organizations ?? false,
    },
    validate: {
      name: (v) => (v.trim() === "" ? "Enter a name." : null),
    },
  });

  const submit = form.onSubmit((values) => {
    const body = {
      ...values,
      name: values.name.trim(),
      description: values.description.trim(),
    };
    const onError = (error: Error) => {
      if (error instanceof ApiProblem && error.code === "name_taken") {
        form.setFieldError("name", "Another group already has this name.");
      }
    };
    if (isNew) {
      create.mutate(body, { onSuccess: onDone, onError });
    } else {
      update.mutate({ id: group.id, body }, { onSuccess: onDone, onError });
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
      <Stack gap="md" maw="40rem">
        {failed && (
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
        <MultiSelect
          label="Members"
          placeholder="Search users"
          data={userOptions(users)}
          searchable
          clearable
          nothingFoundMessage="No such user"
          key={form.key("member_ids")}
          {...form.getInputProps("member_ids")}
        />
        <Stack gap="sm">
          <MultiSelect
            label="Organization Access"
            description="Members can access these, on top of their own."
            placeholder="Search organizations"
            data={organizationOptions(
              organizations,
              form.getValues().organization_ids,
            )}
            searchable
            clearable
            nothingFoundMessage="No such organization"
            key={form.key("organization_ids")}
            {...form.getInputProps("organization_ids")}
          />
          <Checkbox
            label="Automatically add new organizations to this group"
            description={
              allOrganizations
                ? undefined
                : "Only someone with access to all organizations can turn this on."
            }
            disabled={
              !allOrganizations && !form.getValues().auto_add_organizations
            }
            key={form.key("auto_add_organizations")}
            {...form.getInputProps("auto_add_organizations", {
              type: "checkbox",
            })}
          />
        </Stack>
        <Group justify="flex-end" gap="sm">
          <Button variant="default" onClick={onDone}>
            Cancel
          </Button>
          <Button type="submit" loading={mutation.isPending}>
            {isNew ? "Create Group" : "Save"}
          </Button>
        </Group>
      </Stack>
    </form>
  );
}
