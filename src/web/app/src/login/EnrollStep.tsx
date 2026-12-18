// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import {
  ActionIcon,
  Alert,
  Anchor,
  Button,
  Center,
  Code,
  CopyButton,
  Group,
  Loader,
  PasswordInput,
  Stack,
  Text,
  TextInput,
  Title,
  Tooltip,
} from "@mantine/core";
import { IconAlertCircle, IconCheck, IconCopy } from "@tabler/icons-react";
import { useEffect, useRef, useState } from "react";
import { ApiProblem } from "../api/problem";
import {
  groupSecret,
  isTotpCode,
  useConfirmTotp,
  useEnrollTotp,
  type TotpEnrollment,
} from "../auth/mfa";
import { QrCode } from "../components/QrCode";

interface Props {
  /** The password just used to sign in, or null to ask for it again. */
  password: string | null;
  /** Turned on: the recovery codes to show once. */
  onEnabled: (recoveryCodes: string[]) => void;
  onSignOut: () => void;
}

function enrollMessage(error: Error): string {
  if (error instanceof ApiProblem) {
    if (error.code === "invalid_credentials") return "Incorrect password.";
    if (error.status === 429) return "Too many attempts. Try again in a few minutes.";
  }
  return "Could not start the setup. Try again.";
}

/**
 * Setting up an authenticator app on the sign-in card, for a user the
 * instance requires to have one: the QR code with the key under it, then a
 * code from the app to confirm.
 */
export function EnrollStep({ password, onEnabled, onSignOut }: Props) {
  const enroll = useEnrollTotp();
  const [enrollment, setEnrollment] = useState<TotpEnrollment | null>(null);
  const [typedPassword, setTypedPassword] = useState("");
  const [timedOut, setTimedOut] = useState(false);
  // The password, once known: from the step before, or typed here.
  const [known, setKnown] = useState(password);
  const started = useRef(false);

  const start = (pw: string) => {
    setKnown(pw);
    enroll.mutate(pw, {
      onSuccess: (e) => {
        setEnrollment(e);
      },
    });
  };

  // With the password from the step before, the setup starts at once.
  useEffect(() => {
    if (started.current || password === null) return;
    started.current = true;
    start(password);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- once, on arrival
  }, []);

  const restart = () => {
    setEnrollment(null);
    setTimedOut(true);
    if (known !== null) start(known);
  };

  const heading = (
    <Stack gap={4}>
      <Title order={2} size="h4">
        Set up two-factor authentication
      </Title>
      <Text size="sm" c="dimmed">
        Your administrator requires a second step when you sign in: a code from an authenticator
        app on your phone.
      </Text>
    </Stack>
  );

  const signOut = (
    <Center>
      <Anchor component="button" type="button" size="xs" onClick={onSignOut}>
        Sign out
      </Anchor>
    </Center>
  );

  if (enrollment === null) {
    if (known !== null && !enroll.isError) {
      return (
        <Stack gap="md">
          {heading}
          <Center py="md">
            <Loader size="sm" aria-label="Preparing" />
          </Center>
        </Stack>
      );
    }
    return (
      <form
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          if (typedPassword !== "") start(typedPassword);
        }}
      >
        <Stack gap="md">
          {heading}
          {timedOut && !enroll.isError && (
            <Alert color="yellow" variant="light" icon={<IconAlertCircle aria-hidden />}>
              The setup timed out. Confirm your password to start again.
            </Alert>
          )}
          {enroll.isError && (
            <Alert color="red" variant="light" icon={<IconAlertCircle aria-hidden />}>
              {enrollMessage(enroll.error)}
            </Alert>
          )}
          <PasswordInput
            label="Password"
            description="Confirm your password to begin."
            autoComplete="current-password"
            autoFocus
            disabled={enroll.isPending}
            value={typedPassword}
            onChange={(e) => {
              setTypedPassword(e.currentTarget.value);
            }}
          />
          <Button type="submit" fullWidth loading={enroll.isPending}>
            Continue
          </Button>
          {signOut}
        </Stack>
      </form>
    );
  }

  return (
    <Stack gap="md">
      {heading}
      <ScanAndConfirm enrollment={enrollment} onEnabled={onEnabled} onTimedOut={restart} />
      {signOut}
    </Stack>
  );
}

function ScanAndConfirm({
  enrollment,
  onEnabled,
  onTimedOut,
}: {
  enrollment: TotpEnrollment;
  onEnabled: (recoveryCodes: string[]) => void;
  onTimedOut: () => void;
}) {
  const confirm = useConfirmTotp();
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const send = (value: string) => {
    if (!isTotpCode(value)) {
      setError("Enter the 6-digit code from the app.");
      return;
    }
    setError(null);
    confirm.mutate(value, {
      onSuccess: (r) => {
        onEnabled(r.recovery_codes);
      },
      onError: (e) => {
        setCode("");
        if (e instanceof ApiProblem && e.code === "mfa_no_pending_enrollment") {
          onTimedOut();
          return;
        }
        setError(
          e instanceof ApiProblem && e.code === "mfa_invalid_code"
            ? "That code is not correct. Check the app and try again."
            : "Could not check the code. Try again.",
        );
        inputRef.current?.focus();
      },
    });
  };

  return (
    <form
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        send(code);
      }}
    >
      <Stack gap="md">
        <Text size="sm">1. Scan this QR code with your authenticator app.</Text>
        <Center>
          <QrCode value={enrollment.otpauth_uri} label="QR code to add Papyrus to your authenticator app" />
        </Center>
        <Stack gap={4} align="center">
          <Text size="xs" c="dimmed">
            Cannot scan it? Enter this key in the app instead:
          </Text>
          <Group gap="xs" wrap="nowrap">
            <Code fz="sm" aria-label="Setup key">
              {groupSecret(enrollment.secret)}
            </Code>
            <CopyButton value={enrollment.secret}>
              {({ copied, copy }) => (
                <Tooltip label={copied ? "Copied" : "Copy key"} withArrow>
                  <ActionIcon
                    variant="subtle"
                    color={copied ? "teal" : "gray"}
                    onClick={copy}
                    aria-label="Copy key"
                  >
                    {copied ? <IconCheck size="1rem" aria-hidden /> : <IconCopy size="1rem" aria-hidden />}
                  </ActionIcon>
                </Tooltip>
              )}
            </CopyButton>
          </Group>
        </Stack>
        <TextInput
          label="2. Enter the 6-digit code the app shows"
          placeholder="123456"
          inputMode="numeric"
          autoComplete="one-time-code"
          maxLength={7}
          disabled={confirm.isPending}
          ref={inputRef}
          value={code}
          error={error}
          onChange={(e) => {
            const next = e.currentTarget.value;
            setCode(next);
            if (isTotpCode(next)) send(next);
          }}
        />
        <Button type="submit" fullWidth loading={confirm.isPending}>
          Turn On
        </Button>
      </Stack>
    </form>
  );
}
