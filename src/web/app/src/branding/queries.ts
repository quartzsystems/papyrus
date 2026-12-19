// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The instance's look, and the branding and e-mail settings behind it.

import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type Branding = Schemas["BrandingView"];
export type BrandingSettings = Schemas["BrandingSettingsView"];
export type UpdateBranding = Schemas["UpdateBranding"];
export type EmailSettings = Schemas["EmailSettingsView"];
export type UpdateEmailSettings = Schemas["UpdateEmailSettings"];

/** How the instance looks: asked once, signed in or not. */
export const brandingQueryOptions = queryOptions({
  queryKey: queryKeys.branding,
  queryFn: async (): Promise<Branding> => {
    const { data, error, response } = await api.GET("/api/v1/branding");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
  staleTime: Infinity,
  retry: false,
});

export const brandingSettingsQueryOptions = queryOptions({
  queryKey: queryKeys.brandingSettings,
  queryFn: async (): Promise<BrandingSettings> => {
    const { data, error, response } = await api.GET("/api/v1/settings/branding");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

export const emailSettingsQueryOptions = queryOptions({
  queryKey: queryKeys.emailSettings,
  queryFn: async (): Promise<EmailSettings> => {
    const { data, error, response } = await api.GET("/api/v1/settings/email");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** Settings saved: everyone's look follows at once, and whether reset by email is offered. */
function useBrandingSaved() {
  const queryClient = useQueryClient();
  return (saved: BrandingSettings) => {
    const before = queryClient.getQueryData<BrandingSettings>(queryKeys.brandingSettings);
    queryClient.setQueryData(queryKeys.brandingSettings, saved);
    queryClient.setQueryData(queryKeys.branding, (old: Branding | undefined) => ({
      accent: saved.accent,
      radius: saved.radius,
      logo_url: saved.logo_url,
      password_reset: old?.password_reset ?? false,
    }));
    // The site URL decides, with email, whether the sign-in page offers reset.
    if (before?.site_url !== saved.site_url) {
      void queryClient.invalidateQueries({ queryKey: queryKeys.branding });
    }
  };
}

/** PUT /api/v1/settings/branding. */
export function useUpdateBranding() {
  const saved = useBrandingSaved();
  return useMutation({
    mutationFn: async (body: UpdateBranding): Promise<BrandingSettings> => {
      const { data, error, response } = await api.PUT("/api/v1/settings/branding", { body });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: saved,
  });
}

/** PUT or DELETE /api/v1/settings/branding/logo: an image, or null for Papyrus's. */
export function useSetBrandingLogo() {
  const saved = useBrandingSaved();
  return useMutation({
    mutationFn: async (image: Blob | null): Promise<BrandingSettings> => {
      const { data, error, response } =
        image === null
          ? await api.DELETE("/api/v1/settings/branding/logo")
          : await api.PUT("/api/v1/settings/branding/logo", {
              // The image goes as it is, not as JSON.
              body: image as unknown as number[],
              bodySerializer: (b: unknown) => b as Blob,
              headers: { "Content-Type": image.type || "image/png" },
            });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: saved,
  });
}

/** PUT /api/v1/settings/email. */
export function useUpdateEmailSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: UpdateEmailSettings): Promise<EmailSettings> => {
      const { data, error, response } = await api.PUT("/api/v1/settings/email", { body });
      if (data === undefined) throw new ApiProblem(response.status, error);
      return data;
    },
    onSuccess: (saved) => {
      queryClient.setQueryData(queryKeys.emailSettings, saved);
      // Whether reset by email is offered follows email being on.
      void queryClient.invalidateQueries({ queryKey: queryKeys.branding });
    },
  });
}

/** POST /api/v1/settings/email/test. */
export function useSendTestEmail() {
  return useMutation({
    mutationFn: async (to: string): Promise<void> => {
      const { error, response } = await api.POST("/api/v1/settings/email/test", {
        body: { to },
      });
      if (!response.ok) throw new ApiProblem(response.status, error);
    },
  });
}
