// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { describe, expect, it } from "vitest";
import { ADA } from "../test/render";
import { displayName } from "./displayName";
import { can } from "./permissions";
import { HOME_PATH, safeRedirect } from "./redirect";

const ORIGIN = "https://docs.example.com";

describe("safeRedirect", () => {
  it.each([
    ["/organizations", "/organizations"],
    ["/organizations/123?tab=sites#top", "/organizations/123?tab=sites#top"],
    ["/admin", "/admin"],
  ])("honors the same-origin path %s", (input, expected) => {
    expect(safeRedirect(input, ORIGIN)).toBe(expected);
  });

  it.each([
    undefined,
    null,
    42,
    "",
    "organizations",
    "//evil.example/x",
    "/\\evil.example",
    "\\\\evil.example",
    "https://evil.example/",
    "https://docs.example.com/organizations",
    "javascript:alert(1)",
    "/\t/evil.example",
    "/login",
    "/login?redirect=/admin",
    "/",
  ])("ignores %j", (input) => {
    expect(safeRedirect(input, ORIGIN)).toBe(HOME_PATH);
  });
});

describe("can", () => {
  it("opens Admin to anyone with an administration permission", () => {
    expect(can(["users.manage"], "admin.access")).toBe(true);
    expect(can(["activity_logs.view"], "admin.access")).toBe(true);
    expect(can(["documentation.create", "organizations.create"], "admin.access")).toBe(false);
    expect(can([], "admin.access")).toBe(false);
  });

  it("checks server permissions as they are", () => {
    expect(can(["users.manage"], "users.manage")).toBe(true);
    expect(can(["users.manage"], "roles.manage")).toBe(false);
  });
});

describe("displayName", () => {
  it("joins first and last name with a space", () => {
    expect(displayName(ADA)).toBe("Ada Lovelace");
  });

  it("does not leave a trailing space for an empty last name", () => {
    expect(displayName({ first_name: "Grace", last_name: "" })).toBe("Grace");
  });
});
