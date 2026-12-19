// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { respondWith, resetApi, result } from "../test/apiMock";
import { ADA, renderApp, sessionFor, signIn } from "../test/render";

vi.mock("../api/client", () => import("../test/apiMock"));
// jsdom draws no images: the picture goes as it is.
vi.mock("../organizations/logo", async (original) => ({
  ...(await original<typeof import("../organizations/logo")>()),
  prepareLogo: (file: File) => Promise.resolve(new Blob([file], { type: "image/png" })),
}));

beforeEach(() => {
  resetApi();
});

describe("Account Settings", () => {
  it("uploads a profile picture and removes it", async () => {
    const user = userEvent.setup();
    signIn(ADA);
    const calls: string[] = [];
    let me = ADA;
    respondWith("GET", "/api/v1/me", () => result(200, sessionFor(me)));
    respondWith("PUT", "/api/v1/me/avatar", () => {
      calls.push("put");
      me = { ...ADA, avatar_url: `/api/v1/users/${ADA.id}/avatar?v=1` };
      return result(200, me);
    });
    respondWith("DELETE", "/api/v1/me/avatar", () => {
      calls.push("delete");
      me = ADA;
      return result(204);
    });
    renderApp("/account");
    expect(await screen.findByRole("heading", { level: 2, name: "Profile Picture" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Remove" })).toBeNull();
    await user.upload(
      screen.getByLabelText("Picture file"),
      new File(["png"], "me.png", { type: "image/png" }),
    );
    // The new picture shows, here and in the header.
    expect(await screen.findByRole("button", { name: "Change Picture" })).toBeTruthy();
    await waitFor(() => {
      expect(
        document.querySelectorAll(`img[src="/api/v1/users/${ADA.id}/avatar?v=1"]`).length,
      ).toBeGreaterThanOrEqual(2);
    });
    await user.click(screen.getByRole("button", { name: "Remove" }));
    expect(await screen.findByRole("button", { name: "Upload Picture" })).toBeTruthy();
    expect(calls).toEqual(["put", "delete"]);
  });
});
