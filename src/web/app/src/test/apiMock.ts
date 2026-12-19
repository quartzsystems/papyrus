// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Stands in for api/client.ts in tests:
//   vi.mock("../api/client", () => import("../test/apiMock"));
// Responses are set per path with `respond`.

import { vi } from "vitest";

export interface MockResult {
  data?: unknown;
  error?: unknown;
  response: Response;
}

/** What the code under test passed: the body and the path parameters. */
export interface MockRequest {
  body?: unknown;
  params?: { path?: Record<string, string>; query?: Record<string, unknown> };
}

type Handler = (
  body: unknown,
  request: MockRequest,
) => MockResult | Promise<MockResult>;

const handlers = new Map<string, Handler>();

/** Answers `METHOD path` with `status` and `data` (or a problem body for errors). */
export function respond(
  method: string,
  path: string,
  status: number,
  data?: unknown,
): void {
  handlers.set(`${method} ${path}`, () => result(status, data));
}

/** Answers `METHOD path` with whatever `handler` returns. */
export function respondWith(
  method: string,
  path: string,
  handler: Handler,
): void {
  handlers.set(`${method} ${path}`, handler);
}

export function result(status: number, data?: unknown): MockResult {
  const response = new Response(null, { status });
  return status >= 200 && status < 300
    ? { data, response }
    : { error: data ?? { code: "error", status }, response };
}

export function resetApi(): void {
  handlers.clear();
  api.GET.mockClear();
  api.POST.mockClear();
  api.PUT.mockClear();
  api.PATCH.mockClear();
  api.DELETE.mockClear();
  setCsrfToken.mockClear();
  setUnauthorizedHandler.mockClear();
  setEnrollmentRequiredHandler.mockClear();
  // Papyrus's own look unless a test says otherwise.
  respond("GET", "/api/v1/branding", 200, {
    accent: null,
    radius: "xs",
    logo_url: null,
  });
  // Every organization shows the built-in sidebar unless a test says otherwise.
  respond("GET", "/api/v1/organizations/{id}/sidebar", 200, {
    groups: [
      {
        title: "Primary",
        items: [
          "contacts",
          "locations",
          "passwords",
          "documents",
          "vendors",
          "configurations",
        ],
      },
    ],
    customized: false,
  });
}

function call(method: string) {
  return async (path: string, init?: MockRequest): Promise<MockResult> => {
    const handler = handlers.get(`${method} ${path}`);
    if (handler === undefined)
      throw new Error(`unexpected request: ${method} ${path}`);
    return handler(init?.body, init ?? {});
  };
}

export const api = {
  GET: vi.fn(call("GET")),
  POST: vi.fn(call("POST")),
  PUT: vi.fn(call("PUT")),
  PATCH: vi.fn(call("PATCH")),
  DELETE: vi.fn(call("DELETE")),
};

export const setCsrfToken = vi.fn();
export const setUnauthorizedHandler = vi.fn();
export const setEnrollmentRequiredHandler = vi.fn();
