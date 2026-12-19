// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Group,
  Modal,
  Select,
  Stack,
  Text,
} from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useState } from "react";
import { BUILT_IN_ROLES } from "./roles";
import { useDeleteRole, type CustomRole } from "./rolesQueries";

type Replacement = "manager" | "editor" | "creator" | "read_only";
const REPLACEMENTS: readonly Replacement[] = [
  "manager",
  "editor",
  "creator",
  "read_only",
];

/** Asks before deleting `role`, and which role its users get; closed while `role` is null. */
export function DeleteRoleModal({
  role,
  onClose,
}: {
  role: CustomRole | null;
  onClose: () => void;
}) {
  return (
    <Modal
      opened={role !== null}
      onClose={onClose}
      title="Delete Role"
      centered
    >
      {/* Remounted for each role, so nothing carries over from the last one. */}
      {role !== null && (
        <DeleteRole key={role.id} role={role} onClose={onClose} />
      )}
    </Modal>
  );
}

function DeleteRole({
  role,
  onClose,
}: {
  role: CustomRole;
  onClose: () => void;
}) {
  const remove = useDeleteRole();
  const [replacement, setReplacement] = useState<Replacement>("read_only");
  return (
    <Stack gap="md">
      {remove.isError && (
        <Alert
          color="red"
          variant="light"
          icon={<IconAlertCircle aria-hidden />}
        >
          {remove.error.message}
        </Alert>
      )}
      <Text size="sm">
        Delete the role <strong>{role.name}</strong>?
      </Text>
      {role.user_count > 0 && (
        <Select
          label={
            role.user_count === 1
              ? "1 user has this role. Give them instead"
              : `${String(role.user_count)} users have this role. Give them instead`
          }
          data={REPLACEMENTS.map((value) => ({
            value,
            label: BUILT_IN_ROLES[value].label,
          }))}
          value={replacement}
          onChange={(v) => {
            const next = REPLACEMENTS.find((r) => r === v);
            if (next !== undefined) setReplacement(next);
          }}
          allowDeselect={false}
        />
      )}
      <Group justify="flex-end" gap="sm">
        <Button variant="default" onClick={onClose} data-autofocus>
          Cancel
        </Button>
        <Button
          color="red.8"
          loading={remove.isPending}
          onClick={() => {
            remove.mutate({ id: role.id, replacement }, { onSuccess: onClose });
          }}
        >
          Delete Role
        </Button>
      </Group>
    </Stack>
  );
}
