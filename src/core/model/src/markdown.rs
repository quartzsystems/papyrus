// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! A document's text: Markdown, with HTML where Markdown has no form for
//! something (`<details>`, `<kbd>`, `<u>`, a sized image). The HTML is
//! cleaned when it is saved: tags and attributes not on the lists below are
//! dropped, and scripts and styles with what they hold. Everything else, the
//! Markdown and code included, is kept byte for byte. Pages clean what they
//! show again; this keeps what is stored harmless too.

use pulldown_cmark::{Event, Options, Parser};

use crate::ValidationError;

/// The longest document text, in characters.
pub const MAX_CONTENT_CHARS: usize = 1_000_000;

/// Tags kept, with their allowed attributes.
const TAGS: &[(&str, &[&str])] = &[
    ("a", &["href", "title"]),
    ("abbr", &["title"]),
    ("b", &[]),
    ("blockquote", &[]),
    ("br", &[]),
    ("caption", &[]),
    ("code", &[]),
    ("col", &["span"]),
    ("colgroup", &["span"]),
    ("dd", &[]),
    ("del", &[]),
    ("details", &["open"]),
    ("div", &["align"]),
    ("dl", &[]),
    ("dt", &[]),
    ("em", &[]),
    ("figcaption", &[]),
    ("figure", &[]),
    ("h1", &["align"]),
    ("h2", &["align"]),
    ("h3", &["align"]),
    ("h4", &["align"]),
    ("h5", &["align"]),
    ("h6", &["align"]),
    ("hr", &[]),
    ("i", &[]),
    ("img", &["src", "alt", "title", "width", "height", "align"]),
    ("ins", &[]),
    ("kbd", &[]),
    ("li", &["value"]),
    ("mark", &[]),
    ("ol", &["start", "type"]),
    ("p", &["align"]),
    ("pre", &[]),
    ("s", &[]),
    ("samp", &[]),
    ("small", &[]),
    ("span", &[]),
    ("strong", &[]),
    ("sub", &[]),
    ("summary", &[]),
    ("sup", &[]),
    ("table", &[]),
    ("tbody", &[]),
    ("td", &["colspan", "rowspan", "align"]),
    ("tfoot", &[]),
    ("th", &["colspan", "rowspan", "align"]),
    ("thead", &[]),
    ("tr", &[]),
    ("u", &[]),
    ("ul", &[]),
    ("var", &[]),
];

/// Tags dropped together with everything up to their end tag.
const DROPPED_WITH_CONTENT: &[&str] = &[
    "script", "style", "iframe", "object", "embed", "template", "noscript", "textarea", "title",
    "xmp", "svg", "math", "select", "button", "form", "frameset", "applet", "noembed", "noframes",
];

/// Attributes holding an address.
const URL_ATTRIBUTES: &[&str] = &["href", "src"];

/// Checks a document's length and cleans its HTML.
pub fn document_content(content: &str) -> Result<String, ValidationError> {
    if content.chars().count() > MAX_CONTENT_CHARS {
        return Err(ValidationError::new(
            "content",
            format!("must be at most {MAX_CONTENT_CHARS} characters"),
        ));
    }
    Ok(clean(content))
}

/// The Markdown with its HTML cleaned; see the module.
pub fn clean(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    // Where the HTML is, merged where pieces touch (an HTML block comes a
    // line at a time).
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        if !matches!(event, Event::Html(_) | Event::InlineHtml(_)) {
            continue;
        }
        match ranges.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => ranges.push(range),
        }
    }
    let mut out = String::with_capacity(markdown.len());
    // A script or the like still open: what follows goes, up to its end tag.
    let mut skipping: Option<String> = None;
    let mut at = 0;
    for range in ranges {
        let (Some(before), Some(html)) =
            (markdown.get(at..range.start), markdown.get(range.clone()))
        else {
            continue;
        };
        if skipping.is_none() {
            out.push_str(before);
        }
        out.push_str(&clean_html(html, &mut skipping));
        at = range.end;
    }
    if skipping.is_none() {
        out.push_str(markdown.get(at..).unwrap_or_default());
    }
    out
}

fn allowed(tag: &str) -> Option<&'static [&'static str]> {
    TAGS.iter().find(|(t, _)| *t == tag).map(|(_, a)| *a)
}

/// One piece of HTML, cleaned. Text between tags is kept as it is.
/// `skipping` names a tag whose content is being dropped, across pieces.
fn clean_html(html: &str, skipping: &mut Option<String>) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    loop {
        if let Some(name) = skipping.as_deref() {
            match past_end_tag(rest, name) {
                Some(after) => {
                    rest = after;
                    *skipping = None;
                }
                None => return out,
            }
        }
        let Some(lt) = rest.find('<') else { break };
        out.push_str(&rest[..lt]);
        rest = &rest[lt..];
        if let Some(after) = rest.strip_prefix("<!--") {
            // A comment: gone, up to its end.
            rest = after.find("-->").map_or("", |end| &after[end + 3..]);
            continue;
        }
        let Some(tag) = Tag::parse(rest) else {
            // Not a tag: a lone "<" in text.
            out.push('<');
            rest = &rest[1..];
            continue;
        };
        rest = &rest[tag.len..];
        if DROPPED_WITH_CONTENT.contains(&tag.name.as_str()) {
            if !tag.closing && !tag.self_closing {
                *skipping = Some(tag.name);
            }
            continue;
        }
        let Some(attributes) = allowed(&tag.name) else {
            // An unknown tag goes; what it held stays.
            continue;
        };
        if tag.closing {
            out.push_str("</");
            out.push_str(&tag.name);
            out.push('>');
            continue;
        }
        out.push('<');
        out.push_str(&tag.name);
        for (name, value) in &tag.attributes {
            if !attributes.contains(&name.as_str()) {
                continue;
            }
            match value {
                None => {
                    out.push(' ');
                    out.push_str(name);
                }
                Some(value) => {
                    if URL_ATTRIBUTES.contains(&name.as_str()) && !safe_url(value) {
                        continue;
                    }
                    out.push(' ');
                    out.push_str(name);
                    out.push_str("=\"");
                    out.push_str(&escape_attribute(value));
                    out.push('"');
                }
            }
        }
        if tag.self_closing {
            out.push_str(" /");
        }
        out.push('>');
    }
    out.push_str(rest);
    out
}

/// What follows the end tag `</name>`, if `html` has one.
fn past_end_tag<'a>(html: &'a str, name: &str) -> Option<&'a str> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find(&format!("</{name}"))?;
    let after = html.get(start..)?;
    Some(after.find('>').map_or("", |end| &after[end + 1..]))
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// An address that cannot run anything: web and mail addresses, and ones
/// within Papyrus. Anything with a scheme of its own, or a character
/// reference that might spell one, is refused.
fn safe_url(value: &str) -> bool {
    let v: String = value
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect::<String>()
        .to_ascii_lowercase();
    if v.starts_with("http://") || v.starts_with("https://") || v.starts_with("mailto:") {
        return true;
    }
    if v.contains('&') {
        return false;
    }
    // Relative: no scheme before the first /, ? or #.
    let head = v.split(['/', '?', '#']).next().unwrap_or_default();
    !head.contains(':')
}

/// A start or end tag, as written.
struct Tag {
    name: String,
    closing: bool,
    self_closing: bool,
    attributes: Vec<(String, Option<String>)>,
    /// Bytes from "<" to ">" inclusive.
    len: usize,
}

impl Tag {
    /// The tag `s` starts with, if it starts with one.
    fn parse(s: &str) -> Option<Self> {
        let bytes = s.as_bytes();
        let mut i = 1;
        let closing = bytes.get(i) == Some(&b'/');
        if closing {
            i += 1;
        }
        let name_start = i;
        if !bytes.get(i)?.is_ascii_alphabetic() {
            return None;
        }
        while bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-')
        {
            i += 1;
        }
        let name = s.get(name_start..i)?.to_ascii_lowercase();
        let mut attributes = Vec::new();
        let mut self_closing = false;
        loop {
            while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
            match bytes.get(i)? {
                b'>' => {
                    return Some(Self {
                        name,
                        closing,
                        self_closing,
                        attributes,
                        len: i + 1,
                    });
                }
                b'/' => {
                    self_closing = true;
                    i += 1;
                    continue;
                }
                _ => {}
            }
            self_closing = false;
            let attr_start = i;
            while bytes
                .get(i)
                .is_some_and(|b| !b.is_ascii_whitespace() && !matches!(b, b'=' | b'>' | b'/'))
            {
                i += 1;
            }
            let attr = s.get(attr_start..i)?.to_ascii_lowercase();
            if attr.is_empty() {
                // A stray character: step over it.
                i += 1;
                continue;
            }
            while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
            if bytes.get(i) != Some(&b'=') {
                attributes.push((attr, None));
                continue;
            }
            i += 1;
            while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
            let value = match bytes.get(i)? {
                quote @ (b'"' | b'\'') => {
                    let start = i + 1;
                    let end = start + s.get(start..)?.find(char::from(*quote))?;
                    i = end + 1;
                    s.get(start..end)?.to_owned()
                }
                _ => {
                    let start = i;
                    while bytes
                        .get(i)
                        .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'>')
                    {
                        i += 1;
                    }
                    s.get(start..i)?.to_owned()
                }
            };
            attributes.push((attr, Some(value)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_and_code_are_kept_exactly() {
        let md = "# Restore\n\n> [!NOTE]\n> Hours.\n\n- [x] done\n\n```html\n<script>alert(1)</script>\n```\n\nUse `<script>` with care.\n";
        assert_eq!(clean(md), md);
    }

    #[test]
    fn allowed_html_stays_and_the_rest_goes() {
        assert_eq!(
            clean("Press <kbd>Ctrl</kbd> + <kbd onclick=\"x()\">R</kbd>."),
            "Press <kbd>Ctrl</kbd> + <kbd>R</kbd>."
        );
        assert_eq!(
            clean(
                "<details open>\n<summary>If it fails</summary>\n\nCheck the log.\n\n</details>\n"
            ),
            "<details open>\n<summary>If it fails</summary>\n\nCheck the log.\n\n</details>\n"
        );
        assert_eq!(clean("a <blink>b</blink> c"), "a b c");
        assert_eq!(clean("x <!-- secret --> y"), "x  y");
    }

    #[test]
    fn scripts_and_styles_go_with_what_they_hold() {
        assert_eq!(
            clean("<script>\nalert(1)\n</script>\n\nafter\n"),
            "\n\nafter\n"
        );
        assert_eq!(clean("a <style>p{}</style> b"), "a  b");
        assert_eq!(clean("<iframe src=\"https://x\"></iframe>ok"), "ok");
        assert_eq!(clean("a <script>never closed\n\nmore"), "a ");
    }

    #[test]
    fn only_safe_addresses_are_kept() {
        assert_eq!(
            clean("<a href=\"https://example.com\" target=\"_blank\">x</a>"),
            "<a href=\"https://example.com\">x</a>"
        );
        assert_eq!(clean("<a href=\"javascript:alert(1)\">x</a>"), "<a>x</a>");
        assert_eq!(
            clean("<a href=\" JaVa\tScRiPt:alert(1)\">x</a>"),
            "<a>x</a>"
        );
        assert_eq!(
            clean("<a href=\"javascript&#58;alert(1)\">x</a>"),
            "<a>x</a>"
        );
        assert_eq!(
            clean("<img src=\"/api/v1/attachments/1/download\" width=300 onerror=x>"),
            "<img src=\"/api/v1/attachments/1/download\" width=\"300\">"
        );
        assert_eq!(clean("<img src=\"data:image/png;base64,AA\">"), "<img>");
    }

    #[test]
    fn quotes_in_values_cannot_break_out() {
        assert_eq!(
            clean("<abbr title='a\" onmouseover=\"x'>A</abbr>"),
            "<abbr title=\"a&quot; onmouseover=&quot;x\">A</abbr>"
        );
    }

    #[test]
    fn length_is_limited() {
        assert!(document_content(&"x".repeat(MAX_CONTENT_CHARS + 1)).is_err());
        assert_eq!(document_content("<u>u</u>").unwrap(), "<u>u</u>");
    }
}
