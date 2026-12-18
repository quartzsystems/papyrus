// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Two-factor authentication: the second step of signing in, and setting up an
// authenticator app on the sign-in card.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, setCsrfToken, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { refetchSession, type SessionInfo } from "./session";

export type TotpEnrollment = Schemas["TotpEnrollment"];
export type RecoveryCodes = Schemas["RecoveryCodes"];

/** The two kinds of code that finish signing in. */
export type SecondFactor = { code: string } | { recovery_code: string };

export type MfaFailure =
  /** The code is wrong (or a recovery code was already used). */
  | "invalid_code"
  /** The sign-in took too long, or too many wrong codes: start again. */
  | "expired"
  | "rate_limited"
  | "unreachable";

/** Why a code was not accepted, in terms the sign-in card can explain. */
export class MfaError extends Error {
  constructor(readonly reason: MfaFailure) {
    super(reason);
    this.name = "MfaError";
  }
}

export const MFA_MESSAGES: Record<MfaFailure, string> = {
  invalid_code: "That code is not correct. Try again.",
  expired: "The sign-in timed out. Enter your password again.",
  rate_limited: "Too many attempts. Try again in a few minutes.",
  unreachable: "Could not reach the server. Try again.",
};

export function mfaMessage(error: unknown): string {
  return MFA_MESSAGES[error instanceof MfaError ? error.reason : "unreachable"];
}

/** POST /api/v1/auth/mfa/verify; the session is then fetched again. */
export function useVerifyMfa() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (factor: SecondFactor): Promise<SessionInfo> => {
      let result;
      try {
        result = await api.POST("/api/v1/auth/mfa/verify", { body: factor });
      } catch {
        throw new MfaError("unreachable");
      }
      const { data, error, response } = result;
      if (data !== undefined) {
        setCsrfToken(data.csrf_token);
        return data;
      }
      const code = (error as { code?: string } | undefined)?.code;
      if (response.status === 401) {
        throw new MfaError(code === "mfa_invalid_code" ? "invalid_code" : "expired");
      }
      if (response.status === 429) throw new MfaError("rate_limited");
      if (response.status === 400) throw new MfaError("invalid_code");
      throw new MfaError("unreachable");
    },
    onSuccess: async () => {
      await refetchSession(queryClient);
    },
  });
}

/** POST /api/v1/me/mfa/totp/enroll: a new secret for the authenticator app. */
export function useEnrollTotp() {
  return useMutation({
    mutationFn: async (password: string): Promise<TotpEnrollment> => {
      const { data, error, response } = await api.POST("/api/v1/me/mfa/totp/enroll", {
        body: { password },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });
}

/** POST /api/v1/me/mfa/totp/confirm: turns it on and returns the recovery codes. */
export function useConfirmTotp() {
  return useMutation({
    mutationFn: async (code: string): Promise<RecoveryCodes> => {
      const { data, error, response } = await api.POST("/api/v1/me/mfa/totp/confirm", {
        body: { code },
      });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
  });
}

/** Six digits, ignoring spaces: what an authenticator app shows. */
export function isTotpCode(value: string): boolean {
  return /^\d{6}$/.test(value.replace(/\s/g, ""));
}

/** The secret in groups of four, easier to type into an app. */
export function groupSecret(secret: string): string {
  return secret.replace(/(.{4})(?=.)/g, "$1 ");
}
