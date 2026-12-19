// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

import { describe, expect, it } from "vitest";
import { renderMarkdown, slug, wordCount } from "./render";

describe("renderMarkdown", () => {
  it("reads task lists, highlights, callouts and code languages", () => {
    const html = renderMarkdown(
      "- [x] done\n- [ ] to do\n\n==hot==\n\n> [!WARNING]\n> Hours.\n\n```bash\nls\n```\n",
    );
    expect(html).toContain('<ul class="tasks">');
    expect(html.match(/<input[^>]*type="checkbox"/g)).toHaveLength(2);
    expect(html).toContain("<mark>hot</mark>");
    expect(html).toContain('class="callout callout-warning"');
    expect(html).toContain('<p class="callout-title">Warning</p>');
    expect(html).not.toContain("[!WARNING]");
    expect(html).toContain('data-lang="bash"');
  });

  it("keeps safe HTML and drops scripts and handlers", () => {
    const html = renderMarkdown(
      'Press <kbd onclick="x()">F8</kbd> <script>alert(1)</script><a href="javascript:alert(1)">x</a>',
    );
    expect(html).toContain("<kbd>F8</kbd>");
    expect(html).not.toContain("script");
    expect(html).not.toContain("onclick");
    expect(html).not.toContain("javascript:");
  });

  it("lists the headings for [toc], with unique ids", () => {
    const html = renderMarkdown("[toc]\n\n# Steps\n\n## Steps\n");
    expect(html).toContain('<a href="#steps">Steps</a>');
    expect(html).toContain('<a href="#steps-2">Steps</a>');
    expect(html).toContain('<h2 id="steps-2">');
  });

  it("opens outside links in a new tab", () => {
    expect(renderMarkdown("[a](https://example.com) [b](/organizations/1)")).toMatch(
      /href="https:\/\/example.com"[^>]*target="_blank"[^>]*>a<\/a> <a href="\/organizations\/1">b/,
    );
  });
});

describe("words", () => {
  it("counts words as they read", () => {
    expect(wordCount("# Two words\n\n- and **three** more")).toBe(5);
    expect(slug("Before you start!")).toBe("before-you-start");
  });
});
