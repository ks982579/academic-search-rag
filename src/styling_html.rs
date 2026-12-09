//! Removes styling HTML from prose; text the author meant as code or math stays.
//! The one HTML cleaner: paper bodies (`chunk`) and titles (`citation`) both use it.
//!
//! Only a fixed list of styling tags goes. Other tag-shaped text (`<eos>`, SSML,
//! MathML) is learning material and stays. Callers pass paragraphs, table rows and
//! titles, never fences or `$$` blocks.

use crate::spans::code_and_math_mask;

const STYLING_TAGS: [&str; 14] = [
    "br", "sup", "sub", "mark", "u", "b", "i", "em", "strong", "span", "p", "div", "font", "scp",
];
const LINE_BREAK_TAG: &str = "br";
const COMMENT_OPEN: &str = "<!--";
pub const COMMENT_CLOSE: &str = "-->";

pub struct Cleaned {
    pub text: String,
    /// Byte offset (in the input) of the first `<!--` that never closes. Its text is kept.
    // Read by tests only; the chunker reports the warning itself.
    #[allow(dead_code)]
    pub unclosed_comment_at: Option<usize>,
}

/// One comment delimiter found outside inline code and math.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentMarker {
    Open,
    Close,
}

/// Comments go first, then tags, so a tag inside a removed comment costs nothing.
pub fn strip_styling_html(text: &str) -> Cleaned {
    let markers: Vec<(usize, CommentMarker)> = comment_markers_in(text);
    let kinds: Vec<CommentMarker> = markers.iter().map(|(_, kind)| *kind).collect();
    let matches: CommentMatches = match_comment_markers(&kinds);
    let ranges: Vec<(usize, usize)> = matches
        .removed
        .iter()
        .map(|&(open, close)| (markers[open].0, markers[close].0 + COMMENT_CLOSE.len()))
        .collect();
    Cleaned {
        text: strip_tags(&without_ranges(text, &ranges)),
        unclosed_comment_at: matches.unclosed.first().map(|&open| markers[open].0),
    }
}

/// `<!--` and `-->` in order with their byte offsets; those inside inline code or
/// math are text.
pub fn comment_markers_in(text: &str) -> Vec<(usize, CommentMarker)> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let protected: Vec<bool> = code_and_math_mask(&chars);
    let mut markers: Vec<(usize, CommentMarker)> = Vec::new();
    let mut index: usize = 0;
    while index < chars.len() {
        let byte: usize = chars[index].0;
        let rest: &str = &text[byte..];
        let found: Option<(CommentMarker, usize)> = if protected[index] {
            None
        } else if rest.starts_with(COMMENT_OPEN) {
            Some((CommentMarker::Open, COMMENT_OPEN.len()))
        } else if rest.starts_with(COMMENT_CLOSE) {
            Some((CommentMarker::Close, COMMENT_CLOSE.len()))
        } else {
            None
        };
        match found {
            Some((kind, length)) => {
                markers.push((byte, kind));
                while index < chars.len() && chars[index].0 < byte + length {
                    index += 1;
                }
            }
            None => index += 1,
        }
    }
    markers
}

/// Result of matching markers like brackets. Indices point into the marker list.
#[derive(Debug, PartialEq, Eq)]
pub struct CommentMatches {
    /// Outermost matched pairs `(open, close)`, in order: each is removed whole.
    pub removed: Vec<(usize, usize)>,
    /// `<!--` markers that never close.
    pub unclosed: Vec<usize>,
}

/// Each `<!--` is pushed, each `-->` pops one; a `-->` with nothing open is text. A
/// pair inside an unclosed `<!--` is still a pair, so it is removed.
pub fn match_comment_markers(markers: &[CommentMarker]) -> CommentMatches {
    let mut open_stack: Vec<usize> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (index, kind) in markers.iter().enumerate() {
        match kind {
            CommentMarker::Open => open_stack.push(index),
            CommentMarker::Close => {
                if let Some(open) = open_stack.pop() {
                    pairs.push((open, index));
                }
            }
        }
    }
    pairs.sort_unstable();
    let mut removed: Vec<(usize, usize)> = Vec::new();
    for (open, close) in pairs {
        let is_nested: bool = removed
            .last()
            .is_some_and(|&(_, last_close)| close < last_close);
        if !is_nested {
            removed.push((open, close));
        }
    }
    CommentMatches {
        removed,
        unclosed: open_stack,
    }
}

/// `text` without the byte ranges (sorted, not overlapping).
pub fn without_ranges(text: &str, ranges: &[(usize, usize)]) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut position: usize = 0;
    for &(start, end) in ranges {
        kept.push_str(&text[position..start]);
        position = end;
    }
    kept.push_str(&text[position..]);
    kept
}

fn strip_tags(text: &str) -> String {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let protected: Vec<bool> = code_and_math_mask(&chars);
    let mut kept = String::with_capacity(text.len());
    let mut index: usize = 0;
    while index < chars.len() {
        let (byte, character) = chars[index];
        let tag: Option<(usize, &str)> = if character == '<' && !protected[index] {
            styling_tag(&text[byte..])
        } else {
            None
        };
        match tag {
            Some((length, replacement)) => {
                kept.push_str(replacement);
                while index < chars.len() && chars[index].0 < byte + length {
                    index += 1;
                }
            }
            None => {
                kept.push(character);
                index += 1;
            }
        }
    }
    kept
}

/// `(byte length, replacement)` when `rest` starts with a styling tag. A tag is `<`,
/// an optional `/`, a listed name, then `>`, `/>` or whitespace and `name=` attributes
/// up to `>`. Prose such as `k <i n and m> 3` is not a tag, and a tag never spans lines.
fn styling_tag(rest: &str) -> Option<(usize, &'static str)> {
    let after_open: &str = &rest[1..];
    let after_slash: &str = after_open.strip_prefix('/').unwrap_or(after_open);
    let name_length: usize = after_slash
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(after_slash.len());
    let name: &str = &after_slash[..name_length];
    let tag: &str = STYLING_TAGS
        .iter()
        .find(|tag| tag.eq_ignore_ascii_case(name))?;
    let tag_end: usize = tag_end_length(&after_slash[name_length..])?;
    let slash_length: usize = after_open.len() - after_slash.len();
    let length: usize = 1 + slash_length + name_length + tag_end;
    let replacement: &str = if tag.eq_ignore_ascii_case(LINE_BREAK_TAG) {
        " "
    } else {
        ""
    };
    Some((length, replacement))
}

/// Bytes from the end of the tag name through `>`, when the rest is tag-shaped.
fn tag_end_length(after_name: &str) -> Option<usize> {
    if after_name.starts_with('>') {
        return Some(1);
    }
    if after_name.starts_with("/>") {
        return Some(2);
    }
    if !after_name.starts_with(char::is_whitespace) {
        return None;
    }
    let close: usize = after_name.find('>')?;
    let inside: &str = &after_name[..close];
    if inside.contains(['\n', '<']) {
        return None;
    }
    let attributes: &str = inside.trim();
    let attributes: &str = attributes
        .strip_suffix('/')
        .unwrap_or(attributes)
        .trim_end();
    (attributes.is_empty() || starts_with_attribute(attributes)).then_some(close + 1)
}

fn starts_with_attribute(attributes: &str) -> bool {
    attributes.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_:.".contains(c))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &str) -> String {
        strip_styling_html(text).text
    }

    #[test]
    fn each_styling_tag_is_removed_and_text_kept() {
        for tag in [
            "sup", "sub", "mark", "u", "b", "i", "em", "strong", "span", "p", "div", "font",
        ] {
            assert_eq!(clean(&format!("a<{tag}>b 41</{tag}>c")), "ab 41c", "{tag}");
        }
    }

    #[test]
    fn br_becomes_a_space() {
        assert_eq!(
            clean("one<br>two<br/>three<br />four"),
            "one two three four"
        );
    }

    #[test]
    fn tags_match_any_case_with_attributes() {
        let text = "<B>bold</B> <SPAN class=\"x\">y</SPAN> <Font color='red'>z</Font>";
        assert_eq!(clean(text), "bold y z");
    }

    #[test]
    fn self_closing_styling_tags_are_removed() {
        assert_eq!(clean("a<span/>b<p />c"), "abc");
    }

    #[test]
    fn other_tag_shaped_text_stays() {
        let text = "<eos> <prosody rate=\"slow\">x</prosody> <mi>x</mi> <s>t</s> <bdi>q</bdi> <pre>r</pre> <b-x>";
        assert_eq!(clean(text), text);
    }

    #[test]
    fn unfinished_tag_shapes_stay() {
        let text = "a < b and c<br and <b";
        assert_eq!(clean(text), text);
    }

    #[test]
    fn inline_code_is_kept_as_is() {
        assert_eq!(
            clean("`<strong>x</strong>` and <b>y</b> and ``<i>z</i>``"),
            "`<strong>x</strong>` and y and ``<i>z</i>``"
        );
    }

    #[test]
    fn balanced_math_is_kept_as_is() {
        assert_eq!(clean("$a<b>c$ and <i>t</i>"), "$a<b>c$ and t");
    }

    #[test]
    fn unbalanced_dollar_protects_nothing() {
        assert_eq!(clean("costs $5 <b>x</b>"), "costs $5 x");
    }

    #[test]
    fn unbalanced_backtick_protects_nothing() {
        assert_eq!(clean("a ` <b>x</b>"), "a ` x");
    }

    #[test]
    fn comments_are_removed_even_over_several_lines() {
        assert_eq!(clean("Keep<!-- note -->this"), "Keepthis");
        assert_eq!(clean("a<!--\nmulti\nline-->b"), "ab");
    }

    #[test]
    fn unclosed_comment_stays_and_is_reported() {
        let cleaned = strip_styling_html("ab <!-- never closed <b>x</b>");
        assert_eq!(cleaned.text, "ab <!-- never closed x");
        assert_eq!(cleaned.unclosed_comment_at, Some(3));
    }

    #[test]
    fn comment_inside_inline_code_is_kept() {
        let cleaned = strip_styling_html("`<!-- c -->` and `<!-- open`");
        assert_eq!(cleaned.text, "`<!-- c -->` and `<!-- open`");
        assert_eq!(cleaned.unclosed_comment_at, None);
    }

    #[test]
    fn text_without_html_is_unchanged() {
        assert_eq!(clean("plain 12 text é"), "plain 12 text é");
    }

    #[test]
    fn prose_comparisons_that_look_like_tags_stay() {
        for text in [
            "For all 1 <i \u{2264} n we have k > 3 and more.",
            "If a <b then c > d holds.",
            "We test p <p and q> r.",
        ] {
            assert_eq!(clean(text), text);
        }
    }

    #[test]
    fn tag_never_crosses_a_newline() {
        let text = "a <b\nc>d and <span\nclass=x>e";
        assert_eq!(clean(text), text);
    }

    #[test]
    fn attribute_values_may_hold_spaces_and_closing_tags_may_have_one() {
        assert_eq!(clean("x<span style=\"a b\">y</b >z"), "xyz");
    }

    #[test]
    fn scp_is_a_styling_tag() {
        assert_eq!(clean("<SCP>LLM</SCP>s"), "LLMs");
    }

    #[test]
    fn nested_comments_go_whole() {
        assert_eq!(clean("a <!-- x <!-- y --> z --> b"), "a  b");
    }

    #[test]
    fn stray_comment_close_is_text() {
        let cleaned = strip_styling_html("a --> b");
        assert_eq!(cleaned.text, "a --> b");
        assert_eq!(cleaned.unclosed_comment_at, None);
    }

    #[test]
    fn unclosed_outer_comment_loses_only_inner_pair() {
        let cleaned = strip_styling_html("<!-- A <!-- B --> C");
        assert_eq!(cleaned.text, "<!-- A  C");
        assert_eq!(cleaned.unclosed_comment_at, Some(0));
    }
}
