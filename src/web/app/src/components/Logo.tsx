// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Image, type MantineSize } from "@mantine/core";
import { useQuery } from "@tanstack/react-query";
import logoUrl from "../assets/papyrus-logo-on-dark.svg";
import markUrl from "../assets/papyrus-mark-color.svg";
import { brandingQueryOptions } from "../branding/queries";
import { PRODUCT_NAME } from "./usePageTitle";

interface LogoProps {
  /** `full`: mark and wordmark; `mark`: the mark alone. */
  variant?: "full" | "mark";
  /** Height as a CSS length; the width follows. */
  h: string;
  /** Hide below this breakpoint. */
  visibleFrom?: MantineSize;
  /** Show only below this breakpoint. */
  hiddenFrom?: MantineSize;
}

/**
 * The instance's own logo when Branding sets one, the same at every size;
 * otherwise the Papyrus logo, from the brand assets (dark-background variant).
 */
export function Logo({
  variant = "full",
  h,
  visibleFrom,
  hiddenFrom,
}: LogoProps) {
  const own = useQuery(brandingQueryOptions).data?.logo_url ?? null;
  return (
    <Image
      src={own ?? (variant === "full" ? logoUrl : markUrl)}
      alt={PRODUCT_NAME}
      h={h}
      w="auto"
      fit="contain"
      visibleFrom={visibleFrom}
      hiddenFrom={hiddenFrom}
      draggable={false}
    />
  );
}
