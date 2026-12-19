// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Checkbox,
  Group,
  Paper,
  SimpleGrid,
  Stack,
  Text,
  ThemeIcon,
} from "@mantine/core";
import { IconCheck, IconMinus } from "@tabler/icons-react";
import type { ServerPermission } from "../auth/permissions";
import { PERMISSION_SECTIONS } from "./roles";

/** Every permission, ticked or not, grouped by section; changeable unless `onChange` is absent. */
export function PermissionChecklist({
  value,
  onChange,
}: {
  value: readonly ServerPermission[];
  onChange?: (value: ServerPermission[]) => void;
}) {
  const toggle = (key: ServerPermission, on: boolean) => {
    if (onChange === undefined) return;
    onChange(on ? [...value, key] : value.filter((p) => p !== key));
  };
  return (
    <SimpleGrid cols={{ base: 1, md: 2 }} spacing="md">
      {PERMISSION_SECTIONS.map((section) => {
        const locked =
          onChange === undefined || section.administratorOnly === true;
        return (
          <Paper
            key={section.title}
            component="section"
            aria-label={section.title}
            withBorder
            p="md"
          >
            <Stack gap="sm">
              <div>
                <Text component="h3" size="sm" fw={600}>
                  {section.title}
                </Text>
                {section.note !== undefined && (
                  <Text size="xs" c="dimmed">
                    {section.note}
                  </Text>
                )}
              </div>
              {onChange !== undefined && section.administratorOnly === true && (
                <Text size="xs" c="dimmed">
                  Only administrators have these; a custom role cannot.
                </Text>
              )}
              {section.permissions.map((p) =>
                locked ? (
                  <ReadOnlyPermission
                    key={p.key}
                    label={p.label}
                    description={p.description}
                    on={value.includes(p.key)}
                  />
                ) : (
                  <Checkbox
                    key={p.key}
                    label={p.label}
                    description={p.description}
                    checked={value.includes(p.key)}
                    onChange={(e) => {
                      toggle(p.key, e.currentTarget.checked);
                    }}
                  />
                ),
              )}
            </Stack>
          </Paper>
        );
      })}
    </SimpleGrid>
  );
}

function ReadOnlyPermission({
  label,
  description,
  on,
}: {
  label: string;
  description: string;
  on: boolean;
}) {
  return (
    <Group gap="sm" wrap="nowrap" align="flex-start">
      <ThemeIcon
        size="sm"
        variant={on ? "filled" : "transparent"}
        color={on ? undefined : "gray"}
        aria-label={on ? "Allowed" : "Not allowed"}
        role="img"
      >
        {on ? <IconCheck size="0.875rem" /> : <IconMinus size="0.875rem" />}
      </ThemeIcon>
      <div>
        <Text size="sm" c={on ? undefined : "dimmed"}>
          {label}
        </Text>
        <Text size="xs" c="dimmed">
          {description}
        </Text>
      </div>
    </Group>
  );
}
