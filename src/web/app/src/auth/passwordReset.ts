// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Resetting a forgotten password with a link sent by email.

import { useMutation } from "@tanstack/react-query";
import { api } from "../api/client";
import { ApiProblem } from "../api/problem";

/** POST /api/v1/auth/password-reset: a link to this address, if it has an account. */
export function useRequestPasswordReset() {
  return useMutation({
    mutationFn: async (email: string): Promise<void> => {
      const { error, response } = await api.POST("/api/v1/auth/password-reset", {
        body: { email },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
  });
}

/** Whether a link's token still works: true, false, or a problem reaching the server. */
export async function checkPasswordReset(token: string): Promise<boolean> {
  const { error, response } = await api.POST("/api/v1/auth/password-reset/check", {
    body: { token },
  });
  if (response.ok) return true;
  if (response.status === 410) return false;
  throw new ApiProblem(response.status, error);
}

/** POST /api/v1/auth/password-reset/complete. */
export function useCompletePasswordReset() {
  return useMutation({
    mutationFn: async (body: { token: string; password: string }): Promise<void> => {
      const { error, response } = await api.POST("/api/v1/auth/password-reset/complete", {
        body,
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
  });
}

/** POST /api/v1/users/{id}/password-reset-email: an administrator sends a link. */
export function useSendPasswordResetEmail() {
  return useMutation({
    mutationFn: async (id: string): Promise<void> => {
      const { error, response } = await api.POST("/api/v1/users/{id}/password-reset-email", {
        params: { path: { id } },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
  });
}
