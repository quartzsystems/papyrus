// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { ActionIcon, Tooltip } from "@mantine/core";
import { IconCheck, IconCopy, IconX } from "@tabler/icons-react";
import { useEffect, useState, type ReactNode } from "react";
import { clearClipboardLater } from "./reveal";

/**
 * Copies text that may still have to be fetched, such as a password's value.
 * The clipboard is written within the click, with the text to follow, so
 * browsers that need the click allow it. Returns the text copied.
 */
export async function copyText(text: string | Promise<string>): Promise<string> {
  if (typeof text !== "string" && typeof ClipboardItem !== "undefined") {
    const item = new ClipboardItem({
      "text/plain": text.then((t) => new Blob([t], { type: "text/plain" })),
    });
    await navigator.clipboard.write([item]);
    return text;
  }
  const t = await text;
  await navigator.clipboard.writeText(t);
  return t;
}

interface Props {
  /** Says what is copied, such as "Copy Password". */
  label: string;
  /** What to copy; may be fetched, such as a password's value. */
  value: () => string | Promise<string>;
  disabled?: boolean;
  icon?: ReactNode;
  /** A secret: the clipboard is emptied 30 seconds later if it still holds it. */
  secret?: boolean;
}

/** An icon button that copies, then shows a check (or a cross if it failed) for a moment. */
export function CopyButton({ label, value, disabled = false, icon, secret = false }: Props) {
  const [state, setState] = useState<"idle" | "copied" | "failed">("idle");
  useEffect(() => {
    if (state === "idle") return;
    const t = window.setTimeout(() => {
      setState("idle");
    }, 1500);
    return () => {
      window.clearTimeout(t);
    };
  }, [state]);
  const tooltip = state === "copied" ? "Copied" : state === "failed" ? "Could not copy" : label;
  return (
    <Tooltip label={tooltip} openDelay={state === "idle" ? 400 : 0} opened={state === "idle" ? undefined : true}>
      <ActionIcon
        variant="subtle"
        color={state === "copied" ? "teal" : state === "failed" ? "red" : "gray"}
        aria-label={label}
        disabled={disabled}
        onClick={() => {
          copyText(value()).then(
            (copied) => {
              setState("copied");
              if (secret) clearClipboardLater(copied);
            },
            () => {
              setState("failed");
            },
          );
        }}
      >
        {state === "copied" ? (
          <IconCheck aria-hidden size="1rem" stroke={1.75} />
        ) : state === "failed" ? (
          <IconX aria-hidden size="1rem" stroke={1.75} />
        ) : (
          (icon ?? <IconCopy aria-hidden size="1rem" stroke={1.75} />)
        )}
      </ActionIcon>
    </Tooltip>
  );
}
