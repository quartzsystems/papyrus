// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { api } from "../api/client";
import { clearSession } from "./session";

/**
 * Ends the session on the server, forgets everything here and goes to the
 * login page. The local part happens even if the server call fails: the user
 * asked to leave.
 */
export function useSignOut() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return useMutation({
    mutationFn: async () => {
      await api.POST("/api/v1/auth/logout");
    },
    onSettled: async () => {
      clearSession(queryClient);
      await navigate({ to: "/login", replace: true });
    },
  });
}
