// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

export const HOME_PATH = "/dashboard";

/**
 * Where to go after signing in. `redirect` is honored only if it is a
 * same-origin path that starts with a single `/`; anything else (absolute or
 * protocol-relative URLs, backslashes, the login page itself) gives HOME_PATH.
 */
export function safeRedirect(redirect: unknown, origin: string = window.location.origin): string {
  if (typeof redirect !== "string" || !redirect.startsWith("/")) return HOME_PATH;
  if (redirect.startsWith("//") || redirect.includes("\\")) return HOME_PATH;
  // Control characters (tabs and newlines are dropped by URL parsers).
  for (const ch of redirect) {
    const code = ch.charCodeAt(0);
    if (code < 0x20 || code === 0x7f) return HOME_PATH;
  }
  let url: URL;
  try {
    url = new URL(redirect, origin);
  } catch {
    return HOME_PATH;
  }
  if (url.origin !== origin) return HOME_PATH;
  if (url.pathname === "/login" || url.pathname === "/") return HOME_PATH;
  return url.pathname + url.search + url.hash;
}
