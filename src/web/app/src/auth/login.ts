// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, setCsrfToken } from "../api/client";
import { refetchSession } from "./session";

export type LoginFailure = "invalid_credentials" | "rate_limited" | "unreachable";

/** Why signing in failed, in terms the login page can explain. */
export class LoginError extends Error {
  constructor(readonly reason: LoginFailure) {
    super(reason);
    this.name = "LoginError";
  }
}

export interface Credentials {
  email: string;
  password: string;
}

/** POST /api/v1/auth/login, then the session is fetched again. */
export function useLogin() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (credentials: Credentials) => {
      let result;
      try {
        result = await api.POST("/api/v1/auth/login", { body: credentials });
      } catch {
        throw new LoginError("unreachable");
      }
      const { data, response } = result;
      if (data !== undefined) {
        setCsrfToken(data.csrf_token);
        return data;
      }
      if (response.status === 401) throw new LoginError("invalid_credentials");
      if (response.status === 429) throw new LoginError("rate_limited");
      throw new LoginError("unreachable");
    },
    onSuccess: async () => {
      await refetchSession(queryClient);
    },
  });
}

export const LOGIN_MESSAGES: Record<LoginFailure, string> = {
  invalid_credentials: "Incorrect email or password.",
  rate_limited: "Too many attempts. Try again in a few minutes.",
  unreachable: "Could not reach the server. Try again.",
};

export function loginMessage(error: unknown): string {
  return LOGIN_MESSAGES[error instanceof LoginError ? error.reason : "unreachable"];
}
