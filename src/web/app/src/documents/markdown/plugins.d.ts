// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

// Plugins without types of their own, for the markdown-it that has them.

declare module "markdown-it-mark" {
  import type { MarkdownIt } from "markdown-it";
  const mark: (md: MarkdownIt) => void;
  export default mark;
}

declare module "markdown-it-footnote" {
  import type { MarkdownIt } from "markdown-it";
  const footnote: (md: MarkdownIt) => void;
  export default footnote;
}

declare module "markdown-it-emoji" {
  import type { MarkdownIt } from "markdown-it";
  export const full: (md: MarkdownIt) => void;
}
