//! Title, authors and year of a paper, read from its citation files.
//!
//! Each source format has a pure parser: text in, `CitationFields` out.
//! `folder::read_citation` lists a paper folder's files and merges them per field.

pub mod bibtex;
pub mod folder;
pub mod front_matter;
pub mod ris;
#[cfg(test)]
mod test_folder;

/// What one source file says about a paper. A field the source lacks stays empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CitationFields {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub year: Option<i64>,
}

/// A source whose text cannot be read as its format.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SourceError(pub String);

/// Joins wrapped lines, collapses whitespace and drops the markup tags that
/// publishers leave in titles (`<scp>`, `<i>`, `<b>`, `<sup>`, `<sub>`, `<em>`).
pub fn clean_title(raw: &str) -> String {
    let without_tags: String = remove_html_tags(raw);
    without_tags
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

/// Only known tags count, so math like `$a<b$` and URLs in `<...>` survive.
fn remove_html_tags(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest: &str = text;
    while let Some(tag_start) = rest.find('<') {
        kept.push_str(&rest[..tag_start]);
        let after_bracket: &str = &rest[tag_start + 1..];
        match html_tag_length(after_bracket) {
            Some(length) => rest = &after_bracket[length..],
            None => {
                kept.push('<');
                rest = after_bracket;
            }
        }
    }
    kept.push_str(rest);
    kept
}

const KNOWN_TAGS: [&str; 6] = ["scp", "i", "b", "sup", "sub", "em"];

/// Length of the tag body after `<` up to and including `>`, if it is a known tag.
fn html_tag_length(after_bracket: &str) -> Option<usize> {
    let close_at: usize = after_bracket.find(['>', '<'])?;
    if !after_bracket[close_at..].starts_with('>') {
        return None;
    }
    let inside: &str = &after_bracket[..close_at];
    let tag_name: String = inside
        .trim_start_matches('/')
        .split_whitespace()
        .next()?
        .to_ascii_lowercase();
    KNOWN_TAGS
        .contains(&tag_name.as_str())
        .then_some(close_at + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_title_collapses_whitespace_and_trims() {
        assert_eq!(
            clean_title("  A   title\n  wrapped \t here "),
            "A title wrapped here"
        );
    }

    #[test]
    fn clean_title_removes_html_tags() {
        assert_eq!(
            clean_title("Using <scp>LLM</scp>s for <i>math</i>"),
            "Using LLMs for math"
        );
    }

    #[test]
    fn clean_title_keeps_math_and_trailing_period() {
        assert_eq!(clean_title("Bound $a < b$ holds."), "Bound $a < b$ holds.");
    }

    #[test]
    fn clean_title_keeps_comparisons_without_spaces() {
        assert_eq!(
            clean_title("Bounds $a<b$ and $c>d$"),
            "Bounds $a<b$ and $c>d$"
        );
    }

    #[test]
    fn clean_title_keeps_angle_bracket_urls() {
        assert_eq!(
            clean_title("See <https://example.org> here"),
            "See <https://example.org> here"
        );
    }

    #[test]
    fn clean_title_strips_known_tags_in_any_case() {
        assert_eq!(
            clean_title("<SCP>A</SCP> <b>b</b> x<sup>2</sup> y<sub>i</sub> <em>e</em>"),
            "A b x2 yi e"
        );
    }
}
