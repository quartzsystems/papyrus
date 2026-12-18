// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { describe, expect, it } from "vitest";
import { passwordStrength } from "./passwordStrength";

// The same examples as the server's strength_examples test.
const EXAMPLES: [string, number][] = [
  ["", 0],
  ["aaaaaaaaaaaa", 0],
  ["password", 0],
  ["Password1", 0],
  ["abcdefgh", 0],
  ["correcthorse", 2],
  ["Tr0ub4dor&3", 3],
  ["correct horse battery staple", 4],
  ["x7#Lq9!vR2@m", 3],
  ["summer2024", 0],
];

describe("passwordStrength", () => {
  it.each(EXAMPLES)("scores %j as %i, like the server", (password, score) => {
    expect(passwordStrength(password)).toBe(score);
  });
});
