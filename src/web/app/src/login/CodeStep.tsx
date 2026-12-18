// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Alert, Anchor, Button, Group, Stack, Text, TextInput, Title } from "@mantine/core";
import { IconAlertCircle } from "@tabler/icons-react";
import { useEffect, useRef, useState } from "react";
import { MfaError, isTotpCode, mfaMessage, useVerifyMfa } from "../auth/mfa";

interface Props {
  /** The account signing in, to remind the user which one. */
  email: string;
  /** The code was right: there is a session now. */
  onSignedIn: () => void;
  /** Back to the password, with a reason when the sign-in ran out. */
  onRestart: (reason?: string) => void;
}

/** The second step of signing in: a code from the app, or a recovery code. */
export function CodeStep({ email, onSignedIn, onRestart }: Props) {
  const verify = useVerifyMfa();
  const [useRecovery, setUseRecovery] = useState(false);
  const [value, setValue] = useState("");
  const [missing, setMissing] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const busy = verify.isPending;

  // After a wrong code the field is enabled again; then it gets focus.
  useEffect(() => {
    if (verify.isError) inputRef.current?.focus();
  }, [verify.isError]);

  const send = (entered: string) => {
    if (entered.trim() === "") {
      setMissing(true);
      return;
    }
    setMissing(false);
    verify.mutate(useRecovery ? { recovery_code: entered } : { code: entered }, {
      onSuccess: onSignedIn,
      onError: (error) => {
        setValue("");
        if (error instanceof MfaError && error.reason === "expired") onRestart(mfaMessage(error));
      },
    });
  };

  const switchMethod = () => {
    setUseRecovery((r) => !r);
    setValue("");
    setMissing(false);
    verify.reset();
  };

  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        send(value);
      }}
    >
      <Stack gap="md">
        <Stack gap={4}>
          <Title order={2} size="h4">
            Two-factor authentication
          </Title>
          <Text size="sm" c="dimmed">
            {useRecovery
              ? `Enter one of the recovery codes you saved for ${email}.`
              : `Enter the 6-digit code from your authenticator app for ${email}.`}
          </Text>
        </Stack>
        {verify.isError && (
          <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
            {mfaMessage(verify.error)}
          </Alert>
        )}
        <TextInput
          label={useRecovery ? "Recovery code" : "Authentication code"}
          placeholder={useRecovery ? "XXXX-XXXX-XXXX-XXXX" : "123456"}
          inputMode={useRecovery ? "text" : "numeric"}
          autoComplete={useRecovery ? "off" : "one-time-code"}
          autoCapitalize={useRecovery ? "characters" : undefined}
          spellCheck={false}
          maxLength={useRecovery ? 24 : 7}
          // The step exists only to take this code.
          autoFocus
          disabled={busy}
          ref={inputRef}
          value={value}
          error={missing ? (useRecovery ? "Enter a recovery code." : "Enter the code.") : undefined}
          onChange={(e) => {
            const next = e.currentTarget.value;
            setValue(next);
            // Six digits are the whole code: no need to press the button.
            if (!useRecovery && isTotpCode(next)) send(next);
          }}
        />
        <Button type="submit" fullWidth loading={busy}>
          Verify
        </Button>
        <Group justify="space-between" wrap="nowrap">
          <Anchor component="button" type="button" size="xs" onClick={switchMethod}>
            {useRecovery ? "Use your authenticator app" : "Use a recovery code"}
          </Anchor>
          <Anchor
            component="button"
            type="button"
            size="xs"
            onClick={() => {
              onRestart();
            }}
          >
            Back to sign in
          </Anchor>
        </Group>
      </Stack>
    </form>
  );
}
