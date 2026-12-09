//! Removes styling HTML from prose; text the author meant as code or math stays.
//!
//! Only a fixed list of styling tags goes. Other tag-shaped text (`<eos>`, SSML,
//! MathML) is learning material and stays. Callers pass paragraphs and table rows,
//! never fences or `$$` blocks.

use super::spans::code_and_math_mask;

const STYLING_TAGS: [&str; 13] = [
    "br", "sup", "sub", "mark", "u", "b", "i", "em", "strong", "span", "p", "div", "font",
];
const LINE_BREAK_TAG: &str = "br";
const COMMENT_OPEN: &str = "<!--";
const COMMENT_CLOSE: &str = "-->";

pub struct Cleaned {
    pub text: String,
    /// Byte offset of a `<!--` that has no `-->`. The text from there on is kept.
    pub unclosed_comment_at: Option<usize>,
}

pub fn strip_styling_html(text: &str) -> Cleaned {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let protected: Vec<bool> = code_and_math_mask(&chars);
    let mut kept = String::with_capacity(text.len());
    let mut unclosed_comment_at: Option<usize> = None;
    let mut index: usize = 0;
    while index < chars.len() {
        let (byte, character) = chars[index];
        let rest: &str = &text[byte..];
        let removed: Option<(usize, &str)> = match character {
            '<' if !protected[index] && rest.starts_with(COMMENT_OPEN) => {
                let comment: Option<(usize, &str)> = comment_length(rest).map(|len| (len, ""));
                if comment.is_none() {
                    unclosed_comment_at.get_or_insert(byte);
                }
                comment
            }
            '<' if !protected[index] => styling_tag(rest),
            _ => None,
        };
        match removed {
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
    Cleaned {
        text: kept,
        unclosed_comment_at,
    }
}

fn comment_length(rest: &str) -> Option<usize> {
    let body_start: usize = COMMENT_OPEN.len();
    rest[body_start..]
        .find(COMMENT_CLOSE)
        .map(|offset| body_start + offset + COMMENT_CLOSE.len())
}

/// `(byte length, replacement)` when `rest` starts with a styling tag.
fn styling_tag(rest: &str) -> Option<(usize, &'static str)> {
    let after_open: &str = &rest[1..];
    let after_slash: &str = after_open.strip_prefix('/').unwrap_or(after_open);
    let name: &str = &after_slash[..after_slash
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(after_slash.len())];
    let after_name: &str = &after_slash[name.len()..];
    let name_ends_cleanly: bool =
        after_name.starts_with(['>', '/']) || after_name.starts_with(char::is_whitespace);
    let tag: &str = STYLING_TAGS
        .iter()
        .find(|tag| tag.eq_ignore_ascii_case(name))?;
    let close: usize = after_name.find('>')?;
    let has_inner_open: bool = after_name[..close].contains('<');
    if !name_ends_cleanly || has_inner_open {
        return None;
    }
    let length: usize = rest.len() - after_name.len() + close + 1;
    Some((
        length,
        if tag.eq_ignore_ascii_case(LINE_BREAK_TAG) {
            " "
        } else {
            ""
        },
    ))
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
}
