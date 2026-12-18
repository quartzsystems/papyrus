// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Changing one's own sign-in password: POST /api/v1/me/password.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { refetchSession } from "./session";

export type ChangePassword = Schemas["ChangePassword"];

/** Changes the password; the session is read again afterwards. */
export function useChangePassword() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: ChangePassword): Promise<void> => {
      const { error, response } = await api.POST("/api/v1/me/password", { body });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
    onSuccess: async () => {
      await refetchSession(queryClient);
    },
  });
}

/** Why a change was refused, for the field it concerns. */
export function changePasswordProblem(error: Error): {
  field: "current_password" | "new_password" | "code" | null;
  message: string;
} {
  if (error instanceof ApiProblem) {
    switch (error.code) {
      case "invalid_credentials":
        return { field: "current_password", message: "Incorrect password." };
      case "mfa_code_required":
        return { field: "code", message: "Enter a code from your authenticator app." };
      case "mfa_invalid_code":
        return { field: "code", message: "That code is not correct." };
      case "validation_failed":
        return { field: "new_password", message: error.message.replace(/^new_password: /, "") };
      case "rate_limited":
        return { field: null, message: "Too many attempts. Try again in a few minutes." };
      case "busy":
        return { field: null, message: "The server is busy. Try again in a moment." };
    }
  }
  return { field: null, message: "Could not change the password. Try again." };
}
