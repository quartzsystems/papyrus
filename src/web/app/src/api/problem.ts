// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { Schemas } from "./client";

/** A request the server refused, with its problem `code` and `detail`. */
export class ApiProblem extends Error {
  readonly status: number;
  readonly code: string | undefined;

  constructor(status: number, problem: unknown) {
    const p = (problem ?? {}) as Partial<Schemas["Problem"]>;
    super(p.detail ?? `The server answered HTTP ${String(status)}.`);
    this.name = "ApiProblem";
    this.status = status;
    this.code = p.code;
  }
}
