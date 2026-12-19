// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { Typography } from "@mantine/core";
import { useMemo } from "react";
import { renderMarkdown } from "./render";
import classes from "./Markdown.module.css";

/** A document's Markdown, shown as it reads; its HTML cleaned first. */
export function MarkdownView({ source, label }: { source: string; label?: string }) {
  const html = useMemo(() => renderMarkdown(source), [source]);
  return (
    <Typography>
      <div
        className={classes.body}
        aria-label={label}
        role={label === undefined ? undefined : "document"}
        // Cleaned by DOMPurify in renderMarkdown.
        dangerouslySetInnerHTML={{ __html: html }}
      />
    </Typography>
  );
}
