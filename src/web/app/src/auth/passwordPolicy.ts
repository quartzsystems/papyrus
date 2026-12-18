// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// The instance's password policy: GET /api/v1/password-policy. The server
// checks every new password; this lets forms say what is wrong first.

import { queryOptions } from "@tanstack/react-query";
import { api, type Schemas } from "../api/client";
import { ApiProblem } from "../api/problem";
import { queryKeys } from "../api/queryKeys";

export type PasswordPolicy = Schemas["PasswordPolicyView"];

/** The bounds the server allows for the minimum length. */
export const MIN_LENGTH_RANGE = { min: 8, max: 128 } as const;

export const passwordPolicyQueryOptions = queryOptions({
  queryKey: queryKeys.passwordPolicy,
  queryFn: async (): Promise<PasswordPolicy> => {
    const { data, error, response } = await api.GET("/api/v1/password-policy");
    if (data === undefined) throw new ApiProblem(response.status, error);
    return data;
  },
});

/** "a", "a and b", "a, b and c". */
function join(items: string[]): string {
  if (items.length <= 1) return items.join("");
  return `${items.slice(0, -1).join(", ")} and ${items[items.length - 1] ?? ""}`;
}

function classes(policy: PasswordPolicy): string[] {
  const out: string[] = [];
  if (policy.require_uppercase) out.push("an uppercase letter");
  if (policy.require_lowercase) out.push("a lowercase letter");
  if (policy.require_digit) out.push("a digit");
  if (policy.require_symbol) out.push("a symbol");
  return out;
}

/** The rule in a sentence, for a field's description. */
export function describePolicy(policy: PasswordPolicy): string {
  const length = `At least ${String(policy.min_length)} characters`;
  const required = classes(policy);
  return required.length === 0 ? `${length}.` : `${length}, with ${join(required)}.`;
}

/** What `password` lacks, as the server would say it; null if it is fine. */
export function passwordProblem(policy: PasswordPolicy, password: string): string | null {
  const missing: string[] = [];
  // In characters (code points), as the server counts them.
  if ((password.match(/./gsu) ?? []).length < policy.min_length) {
    missing.push(`at least ${String(policy.min_length)} characters`);
  }
  if (policy.require_uppercase && !/\p{Lu}/u.test(password)) missing.push("an uppercase letter");
  if (policy.require_lowercase && !/\p{Ll}/u.test(password)) missing.push("a lowercase letter");
  if (policy.require_digit && !/[0-9]/.test(password)) missing.push("a digit");
  if (policy.require_symbol && !/[^\p{L}\p{N}\s]/u.test(password)) missing.push("a symbol");
  return missing.length === 0 ? null : `Use ${join(missing)}.`;
}
