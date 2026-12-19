// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Input,
  Group,
  MultiSelect,
  PasswordInput,
  Radio,
  Select,
  Stack,
  Text,
  TextInput,
} from "@mantine/core";
import { useForm } from "@mantine/form";
import { IconAlertCircle } from "@tabler/icons-react";
import { useQuery } from "@tanstack/react-query";
import { ApiProblem } from "../api/problem";
import { useAllOrganizations, useCan, useCurrentUser } from "../auth/guards";
import {
  describePolicy,
  passwordPolicyQueryOptions,
  passwordProblem,
} from "../auth/passwordPolicy";
import type { User } from "../auth/session";
import type { Group as UserGroup } from "./groupsQueries";
import { groupOptions, organizationOptions } from "./options";
import type { Organization } from "./organizationsQuery";
import { BUILT_IN_ORDER, BUILT_IN_ROLES, type RoleKey } from "./roles";
import type { Roles } from "./rolesQueries";
import { UserMfaField } from "./UserMfaField";
import { TEMPORARY_NOTE, UserPasswordField } from "./UserPasswordField";
import { useCreateUser, useUpdateUser } from "./users";

const EMAIL = /^[^\s@]+@[^\s@]+$/;
const CUSTOM = "custom:";

/** The role picker's value: a built-in role's key, or "custom:<id>". */
function roleValue(user: User | null): string {
  if (user === null) return "read_only";
  return user.role === "custom" && user.custom_role_id !== null
    ? `${CUSTOM}${user.custom_role_id}`
    : user.role;
}

function parseRole(value: string): {
  role: RoleKey;
  custom_role_id: string | null;
} {
  return value.startsWith(CUSTOM)
    ? { role: "custom", custom_role_id: value.slice(CUSTOM.length) }
    : { role: value as RoleKey, custom_role_id: null };
}

interface Props {
  /** The user to edit, or `null` to create one. */
  user: User | null;
  roles: Roles;
  groups: readonly UserGroup[];
  organizations: readonly Organization[];
  /** After saving or cancelling. */
  onDone: () => void;
}

/** New user, or edit one: name, email, role, organizations, groups, two-factor
 * authentication and (new only) password. */
export function UserForm({
  user,
  roles,
  groups,
  organizations,
  onDone,
}: Props) {
  const me = useCurrentUser();
  const canManageAdmins = useCan("administrators.manage");
  const iHaveAll = useAllOrganizations();
  const isNew = user === null;
  const isMe = user?.id === me.id;
  // The rule for the first password; the server checks it either way.
  const policy = useQuery({ ...passwordPolicyQueryOptions, enabled: isNew });
  const create = useCreateUser();
  const update = useUpdateUser();
  const mutation = isNew ? create : update;

  const form = useForm({
    mode: "controlled",
    initialValues: {
      first_name: user?.first_name ?? "",
      last_name: user?.last_name ?? "",
      email: user?.email ?? "",
      role: roleValue(user),
      access: user === null || user.all_organizations ? "all" : "selected",
      organization_ids: user?.organization_ids ?? [],
      group_ids: user?.group_ids ?? [],
      mfa_required: user?.mfa_required ?? false,
      password: "",
    },
    validate: {
      first_name: (v) => (v.trim() === "" ? "Enter a first name." : null),
      email: (v) =>
        EMAIL.test(v.trim()) ? null : "Enter a valid email address.",
      password: (v) => {
        if (!isNew) return null;
        if (v === "") return "Enter a password.";
        return policy.data === undefined
          ? null
          : passwordProblem(policy.data, v);
      },
    },
  });

  const values = form.getValues();
  const isAdmin = values.role === "admin";
  // Mirrors the server: administrators change every group, others their own.
  const changeable = (g: UserGroup) =>
    me.role === "admin" || g.member_ids.includes(me.id);

  const roleData = [
    {
      group: "Built-in Roles",
      items: BUILT_IN_ORDER.map((key) => ({
        value: key,
        label: BUILT_IN_ROLES[key].label,
        disabled: key === "admin" && !canManageAdmins,
      })),
    },
    ...(roles.custom.length > 0
      ? [
          {
            group: "Custom Roles",
            items: roles.custom.map((r) => ({
              value: `${CUSTOM}${r.id}`,
              label: r.name,
            })),
          },
        ]
      : []),
  ];

  const submit = form.onSubmit((v) => {
    const fields = {
      first_name: v.first_name.trim(),
      last_name: v.last_name.trim(),
      email: v.email.trim(),
      ...parseRole(v.role),
      all_organizations: v.access === "all",
      organization_ids: v.organization_ids,
      group_ids: v.group_ids,
      mfa_required: v.mfa_required,
    };
    const onError = (error: Error) => {
      if (error instanceof ApiProblem && error.code === "email_taken") {
        form.setFieldError(
          "email",
          "Another user already has this email address.",
        );
      }
    };
    if (isNew) {
      create.mutate(
        { ...fields, password: v.password },
        { onSuccess: onDone, onError },
      );
    } else {
      update.mutate(
        { id: user.id, body: fields },
        { onSuccess: onDone, onError },
      );
    }
  });

  const failed =
    mutation.error !== null &&
    !(
      mutation.error instanceof ApiProblem &&
      mutation.error.code === "email_taken"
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
        <Group grow align="flex-start">
          <TextInput
            label="First Name"
            key={form.key("first_name")}
            {...form.getInputProps("first_name")}
          />
          <TextInput
            label="Last Name"
            key={form.key("last_name")}
            {...form.getInputProps("last_name")}
          />
        </Group>
        <TextInput
          label="Email"
          type="email"
          key={form.key("email")}
          {...form.getInputProps("email")}
        />
        <Select
          label="Role"
          data={roleData}
          allowDeselect={false}
          disabled={isMe}
          description={isMe ? "You cannot change your own role." : undefined}
          key={form.key("role")}
          {...form.getInputProps("role")}
        />
        {isAdmin ? (
          <Input.Wrapper label="Organization Access">
            <Text size="sm" c="dimmed">
              Administrators can access every organization.
            </Text>
          </Input.Wrapper>
        ) : (
          <Stack gap="sm">
            <Radio.Group
              label="Organization Access"
              key={form.key("access")}
              {...form.getInputProps("access")}
            >
              <Stack gap="xs" mt="xs">
                <Radio
                  value="all"
                  label="All organizations, including new ones"
                  disabled={!iHaveAll && values.access !== "all"}
                />
                <Radio value="selected" label="Selected organizations" />
              </Stack>
            </Radio.Group>
            {values.access === "selected" && (
              <MultiSelect
                label="Organizations"
                description="Their groups may give them more."
                placeholder="Search organizations"
                data={organizationOptions(
                  organizations,
                  values.organization_ids,
                )}
                searchable
                clearable
                nothingFoundMessage="No such organization"
                key={form.key("organization_ids")}
                {...form.getInputProps("organization_ids")}
              />
            )}
          </Stack>
        )}
        <MultiSelect
          label="Groups"
          placeholder={groups.length === 0 ? "No groups yet" : "Search groups"}
          data={groupOptions(groups).map((o) => {
            const g = groups.find((x) => x.id === o.value);
            return { ...o, disabled: g !== undefined && !changeable(g) };
          })}
          searchable
          clearable
          nothingFoundMessage="No such group"
          key={form.key("group_ids")}
          {...form.getInputProps("group_ids")}
        />
        {isNew && (
          <PasswordInput
            label="Password"
            description={`${policy.data === undefined ? "" : `${describePolicy(policy.data)} `}${TEMPORARY_NOTE} Tell them in person or over a secure channel.`}
            autoComplete="new-password"
            key={form.key("password")}
            {...form.getInputProps("password")}
          />
        )}
        {user !== null &&
          !isMe &&
          !(user.role === "admin" && !canManageAdmins) && (
            <UserPasswordField user={user} />
          )}
        <UserMfaField
          user={user}
          isMe={isMe}
          blocked={user?.role === "admin" && !canManageAdmins}
          required={
            form.getInputProps("mfa_required", { type: "checkbox" }) as {
              checked: boolean;
              onChange: (e: React.ChangeEvent<HTMLInputElement>) => void;
            }
          }
          key={form.key("mfa_required")}
        />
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
