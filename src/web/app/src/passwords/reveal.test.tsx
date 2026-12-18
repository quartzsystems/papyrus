// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { REVEAL_MS, clearClipboardLater, useAutoHide } from "./reveal";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("a shown value", () => {
  it("hides itself after 30 seconds", () => {
    const hide = vi.fn();
    renderHook(() => {
      useAutoHide(true, hide);
    });
    act(() => {
      vi.advanceTimersByTime(REVEAL_MS - 1);
    });
    expect(hide).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(hide).toHaveBeenCalledTimes(1);
  });

  it("hides itself when the tab is hidden or the page is left", () => {
    const hide = vi.fn();
    renderHook(() => {
      useAutoHide(true, hide);
    });
    const visibility = vi.spyOn(document, "visibilityState", "get").mockReturnValue("hidden");
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    expect(hide).toHaveBeenCalledTimes(1);
    visibility.mockReturnValue("visible");
    act(() => {
      window.dispatchEvent(new Event("pagehide"));
    });
    expect(hide).toHaveBeenCalledTimes(2);
  });

  it("does nothing while hidden, and stops when hidden by hand", () => {
    const hide = vi.fn();
    const { rerender } = renderHook(({ active }) => {
      useAutoHide(active, hide);
    }, { initialProps: { active: false } });
    act(() => {
      vi.advanceTimersByTime(REVEAL_MS * 2);
    });
    rerender({ active: true });
    rerender({ active: false });
    act(() => {
      vi.advanceTimersByTime(REVEAL_MS * 2);
    });
    expect(hide).not.toHaveBeenCalled();
  });
});

describe("a copied secret", () => {
  // jsdom has no clipboard; each test puts in one of its own.
  afterEach(() => {
    Reflect.deleteProperty(navigator, "clipboard");
  });

  function clipboard(read: () => Promise<string>) {
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { readText: vi.fn(read), writeText },
    });
    return writeText;
  }

  async function after30Seconds() {
    await act(async () => {
      await vi.advanceTimersByTimeAsync(REVEAL_MS);
    });
  }

  it("is cleared after 30 seconds if the clipboard still holds it", async () => {
    const writeText = clipboard(() => Promise.resolve("x7#Lq9!vR2@m"));
    clearClipboardLater("x7#Lq9!vR2@m");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(REVEAL_MS - 1);
    });
    expect(writeText).not.toHaveBeenCalled();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(writeText).toHaveBeenCalledWith("");
  });

  it("is left alone if something else was copied since", async () => {
    const writeText = clipboard(() => Promise.resolve("something else"));
    clearClipboardLater("x7#Lq9!vR2@m");
    await after30Seconds();
    expect(writeText).not.toHaveBeenCalled();
  });

  it("is left alone if the clipboard cannot be read", async () => {
    const writeText = clipboard(() => Promise.reject(new DOMException("denied", "NotAllowedError")));
    clearClipboardLater("x7#Lq9!vR2@m");
    await after30Seconds();
    expect(writeText).not.toHaveBeenCalled();
  });
});
