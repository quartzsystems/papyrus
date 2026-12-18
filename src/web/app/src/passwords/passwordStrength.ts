// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// How hard a password is to guess: the same rule as the server's
// `model::Strength` (src/core/model/src/password.rs), which stores the score
// when a password is saved. This one drives the meter while typing. Both are
// tested against the same examples; change them together.

export type StrengthScore = 0 | 1 | 2 | 3 | 4;

export const STRENGTH_LABELS: Record<StrengthScore, string> = {
  0: "Very Weak",
  1: "Weak",
  2: "Fair",
  3: "Strong",
  4: "Very Strong",
};

/** Mantine colors for the meter, weakest first. */
export const STRENGTH_COLORS: Record<StrengthScore, string> = {
  0: "red",
  1: "orange",
  2: "yellow",
  3: "teal",
  4: "green",
};

const COMMON = [
  "password", "passw0rd", "qwerty", "letmein", "welcome", "admin", "login", "iloveyou",
  "monkey", "dragon", "master", "sunshine", "princess", "football", "baseball", "shadow",
  "superman", "trustno1", "changeme", "secret", "default", "summer", "winter", "spring",
  "autumn", "abc123", "123456", "111111", "000000",
];

/** Unicode scalar values, like Rust's `chars()`. */
function scalars(s: string): number[] {
  return Array.from(s, (c) => c.codePointAt(0) ?? 0);
}

export function entropyBits(password: string): number {
  const chars = scalars(password);
  if (chars.length === 0) return 0;
  let lower = false;
  let upper = false;
  let digit = false;
  let symbol = false;
  let other = false;
  for (const c of chars) {
    if (c >= 0x61 && c <= 0x7a) lower = true;
    else if (c >= 0x41 && c <= 0x5a) upper = true;
    else if (c >= 0x30 && c <= 0x39) digit = true;
    else if (c < 0x80) symbol = true;
    else other = true;
  }
  const pool =
    (lower ? 26 : 0) + (upper ? 26 : 0) + (digit ? 10 : 0) + (symbol ? 33 : 0) + (other ? 100 : 0);

  // Common words count as one character each.
  const lowered = scalars(password.toLowerCase());
  const counted = chars.map(() => true);
  if (lowered.length === chars.length) {
    for (const word of COMMON) {
      const w = scalars(word);
      let i = 0;
      while (i + w.length <= lowered.length) {
        if (w.every((c, j) => lowered[i + j] === c)) {
          for (let j = i + 1; j < i + w.length; j++) counted[j] = false;
          i += w.length;
        } else {
          i += 1;
        }
      }
    }
  }

  // A character repeating the previous one counts a quarter; one continuing a
  // run (`ab`, `21`) counts half.
  let length = 0;
  chars.forEach((c, i) => {
    if (!counted[i]) return;
    const prev = chars[i - 1];
    const diff = prev === undefined ? null : c - prev;
    length += diff === 0 ? 0.25 : diff === 1 || diff === -1 ? 0.5 : 1;
  });
  return length * Math.log2(pool);
}

export function passwordStrength(password: string): StrengthScore {
  const bits = entropyBits(password);
  if (bits < 28) return 0;
  if (bits < 36) return 1;
  if (bits < 60) return 2;
  if (bits < 80) return 3;
  return 4;
}
