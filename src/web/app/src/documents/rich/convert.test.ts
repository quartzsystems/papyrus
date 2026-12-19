// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import type { JSONContent } from "@tiptap/core";
import { describe, expect, it } from "vitest";
import { markdownToRich, richToMarkdown, serializeBlocks } from "./convert";

const SAMPLE = `# Restoring a file server

Use this runbook when a client's **file server** is lost.
List the restore points with \`restore --list\`.

> [!NOTE]
> Large restores can run for hours.

## Before you start

- [x] Confirm the last good backup
- [ ] Check free space

1. Sign in.
2. Press <kbd>Ctrl</kbd> + <kbd>R</kbd>.

<details>
<summary>If the restore fails</summary>

Check the job log.

</details>

| Host | Role |
| --- | --- |
| fs01 | Files |

[toc]

[docs]: https://example.com/docs
`;

function types(doc: JSONContent): string[] {
  return (doc.content ?? []).map((n) => n.type ?? "");
}

describe("Markdown and the rich view", () => {
  it("reads what it can edit, and keeps the rest raw", () => {
    const { doc } = markdownToRich(SAMPLE);
    expect(types(doc)).toEqual([
      "heading",
      "paragraph",
      "rawBlock",
      "heading",
      "taskList",
      "orderedList",
      "rawBlock",
      "table",
      "rawBlock",
      "rawBlock",
    ]);
    const callout = doc.content?.[2];
    expect(callout?.attrs?.source).toBe("> [!NOTE]\n> Large restores can run for hours.");
    const kbd = JSON.stringify(doc.content?.[5]);
    expect(kbd).toContain('"kbd"');
  });

  it("writes an untouched document back as it was", () => {
    const { doc, originals } = markdownToRich(SAMPLE);
    expect(richToMarkdown(doc, originals)).toBe(SAMPLE);
  });

  it("writes only the changed block in its own way", () => {
    const { doc, originals } = markdownToRich(SAMPLE);
    const paragraph = doc.content?.[1];
    paragraph?.content?.push({ type: "text", text: " Then *call* them." });
    const out = richToMarkdown(doc, originals);
    expect(out).toContain(
      "Use this runbook when a client's **file server** is lost. List the restore points with `restore --list`. Then \\*call\\* them.",
    );
    // The rest is as it was.
    expect(out).toContain("- [x] Confirm the last good backup\n- [ ] Check free space");
    expect(out).toContain("<details>\n<summary>If the restore fails</summary>");
  });

  it("writes marks, links, lists and code as Markdown", () => {
    const md = serializeBlocks([
      {
        type: "paragraph",
        content: [
          { type: "text", text: "Hello " },
          { type: "text", text: "bold ", marks: [{ type: "bold" }] },
          { type: "text", text: "both", marks: [{ type: "bold" }, { type: "italic" }] },
          { type: "text", text: " and " },
          { type: "text", text: "a link", marks: [{ type: "link", attrs: { href: "https://x.test/a b" } }] },
          { type: "text", text: " " },
          { type: "text", text: "F8", marks: [{ type: "kbd" }] },
          { type: "text", text: " " },
          { type: "text", text: "x*y", marks: [{ type: "code" }] },
        ],
      },
      {
        type: "bulletList",
        content: [
          {
            type: "listItem",
            content: [
              { type: "paragraph", content: [{ type: "text", text: "one" }] },
              {
                type: "orderedList",
                attrs: { start: 1 },
                content: [
                  { type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "a" }] }] },
                ],
              },
            ],
          },
        ],
      },
      { type: "codeBlock", attrs: { language: "bash" }, content: [{ type: "text", text: "ls -l" }] },
      { type: "paragraph", content: [{ type: "text", text: "# not a heading <b>" }] },
    ]);
    expect(md).toBe(
      "Hello **bold *both*** and [a link](https://x.test/a%20b) <kbd>F8</kbd> `x*y`\n\n- one\n  1. a\n\n```bash\nls -l\n```\n\n\\# not a heading &lt;b>",
    );
  });

  it("starts an empty document with a paragraph", () => {
    expect(types(markdownToRich("").doc)).toEqual(["paragraph"]);
    expect(richToMarkdown({ type: "doc", content: [{ type: "paragraph" }] })).toBe("");
  });
});
