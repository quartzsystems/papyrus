// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Avatar, Image } from "@mantine/core";

/** Up to two initials: the first letters of the first two words. */
export function initials(name: string): string {
  return name
    .split(/\s+/)
    .map((word) => word.match(/[\p{L}\p{N}]/u)?.[0] ?? "")
    .filter((letter) => letter !== "")
    .slice(0, 2)
    .join("")
    .toUpperCase();
}

/** An organization's logo, whole and uncropped, or its initials in a circle. */
export function OrganizationAvatar({
  name,
  logoUrl,
  size = "3.5rem",
}: {
  name: string;
  logoUrl: string | null;
  size?: string;
}) {
  if (logoUrl !== null) {
    return <Image src={logoUrl} alt="" w={size} h={size} fit="contain" />;
  }
  return (
    <Avatar size={size} color="gray.7" variant="filled" aria-hidden>
      {initials(name)}
    </Avatar>
  );
}
