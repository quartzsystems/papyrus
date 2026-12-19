// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Admin / Settings: the instance's security settings.

import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";
import { refetchSession } from "../auth/session";

export type SecuritySettings = Schemas["SecuritySettings"];

export const securitySettingsQueryOptions = queryOptions({
  queryKey: queryKeys.securitySettings,
  queryFn: async (): Promise<SecuritySettings> => {
    const { data, error, response } = await api.GET(
      "/api/v1/settings/security",
    );
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** PUT /api/v1/settings/security; afterwards the session, which may now need MFA. */
export function useUpdateSecuritySettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: SecuritySettings): Promise<SecuritySettings> => {
      const { data, error, response } = await api.PUT(
        "/api/v1/settings/security",
        { body },
      );
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: async (saved) => {
      queryClient.setQueryData(queryKeys.securitySettings, saved);
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.passwordPolicy }),
        refetchSession(queryClient),
      ]);
    },
  });
}
