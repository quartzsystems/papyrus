// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  Alert,
  Button,
  Checkbox,
  Code,
  CopyButton,
  Group,
  SimpleGrid,
  Stack,
  Text,
  Title,
} from "@mantine/core";
import { IconCheck, IconCopy, IconDownload, IconShieldCheck } from "@tabler/icons-react";
import { useState } from "react";

interface Props {
  codes: string[];
  /** The user has saved them; on into the app. */
  onContinue: () => void;
  busy?: boolean;
}

function download(codes: string[]): void {
  const text = [
    "Papyrus recovery codes",
    "Each code signs you in once, if you cannot use your authenticator app.",
    "",
    ...codes,
    "",
  ].join("\n");
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = "papyrus-recovery-codes.txt";
  link.click();
  URL.revokeObjectURL(url);
}

/** Shows the recovery codes once, after two-factor authentication is turned on. */
export function RecoveryCodesStep({ codes, onContinue, busy = false }: Props) {
  const [saved, setSaved] = useState(false);
  return (
    <Stack gap="md">
      <Alert color="teal" variant="light" icon={<IconShieldCheck aria-hidden />}>
        Two-factor authentication is on.
      </Alert>
      <Stack gap={4}>
        <Title order={2} size="h4">
          Save your recovery codes
        </Title>
        <Text size="sm" c="dimmed">
          If you lose your phone, each code signs you in once instead of the app. They are shown
          only now.
        </Text>
      </Stack>
      <SimpleGrid cols={2} spacing="xs" verticalSpacing="xs" aria-label="Recovery codes">
        {codes.map((c) => (
          <Code key={c} fz="sm" ta="center">
            {c}
          </Code>
        ))}
      </SimpleGrid>
      <Group grow gap="sm">
        <CopyButton value={codes.join("\n")}>
          {({ copied, copy }) => (
            <Button
              variant="default"
              onClick={copy}
              leftSection={copied ? <IconCheck size="1rem" aria-hidden /> : <IconCopy size="1rem" aria-hidden />}
            >
              {copied ? "Copied" : "Copy"}
            </Button>
          )}
        </CopyButton>
        <Button
          variant="default"
          onClick={() => {
            download(codes);
          }}
          leftSection={<IconDownload size="1rem" aria-hidden />}
        >
          Download
        </Button>
      </Group>
      <Checkbox
        label="I have saved my recovery codes"
        checked={saved}
        onChange={(e) => {
          setSaved(e.currentTarget.checked);
        }}
      />
      <Button fullWidth disabled={!saved} loading={busy} onClick={onContinue}>
        Continue
      </Button>
    </Stack>
  );
}
