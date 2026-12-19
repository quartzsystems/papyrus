// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Avatar, type MantineSize } from "@mantine/core";
import { IconUserFilled } from "@tabler/icons-react";
import type { User } from "../auth/session";

/**
 * A user's profile picture, or a gray default picture without one. Decorative:
 * the user's name is always shown or announced next to it.
 */
export function UserAvatar({
  user,
  size,
}: {
  /** Only its picture is used: a user, or an activity entry's actor. */
  user: Pick<User, "avatar_url">;
  size: MantineSize | (string & {});
}) {
  return (
    <Avatar
      src={user.avatar_url}
      alt=""
      aria-hidden
      color="gray"
      variant="filled"
      radius="xl"
      size={size}
    >
      {/* Without a picture: a filled silhouette, centered on the circle. */}
      <IconUserFilled aria-hidden size="62%" color="var(--mantine-color-dark-6)" />
    </Avatar>
  );
}
