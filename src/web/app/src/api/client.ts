// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Typed API client. Request and response types come from schema.d.ts, which is
// generated from the server's OpenAPI document (`just gen-api`). Every request
// goes through `api`; components reach it only through TanStack Query.

import createClient, { type Middleware } from "openapi-fetch";
import type { components, paths } from "./schema";

export type Schemas = components["schemas"];

let csrfToken: string | null = null;

/** Remembers the session's CSRF token (from login or GET /api/v1/me). */
export function setCsrfToken(token: string | null): void {
  csrfToken = token;
}

const SAFE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

/** Sends the CSRF token on every mutating request: the one place it is attached. */
const csrf: Middleware = {
  onRequest({ request }) {
    if (csrfToken !== null && !SAFE_METHODS.has(request.method)) {
      request.headers.set("X-CSRF-Token", csrfToken);
    }
    return request;
  },
};

type UnauthorizedHandler = (request: Request) => void;
let unauthorizedHandler: UnauthorizedHandler | null = null;

/** Called for every 401 response; see auth/unauthorized.ts. */
export function setUnauthorizedHandler(handler: UnauthorizedHandler | null): void {
  unauthorizedHandler = handler;
}

const unauthorized: Middleware = {
  onResponse({ request, response }) {
    if (response.status === 401 && unauthorizedHandler !== null) {
      unauthorizedHandler(request);
    }
    return undefined;
  },
};

type EnrollmentRequiredHandler = () => void;
let enrollmentRequiredHandler: EnrollmentRequiredHandler | null = null;

/**
 * Called when a request is refused because the instance requires two-factor
 * authentication and the user has not set it up; see auth/unauthorized.ts.
 */
export function setEnrollmentRequiredHandler(handler: EnrollmentRequiredHandler | null): void {
  enrollmentRequiredHandler = handler;
}

const enrollmentRequired: Middleware = {
  async onResponse({ response }) {
    if (response.status !== 403 || enrollmentRequiredHandler === null) return undefined;
    const problem = (await response
      .clone()
      .json()
      .catch(() => null)) as { code?: string } | null;
    if (problem?.code === "mfa_enrollment_required" || problem?.code === "password_change_required")
      enrollmentRequiredHandler();
    return undefined;
  },
};

export const api = createClient<paths>({ credentials: "same-origin" });
api.use(csrf, unauthorized, enrollmentRequired);
