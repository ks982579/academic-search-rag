//! Title, authors and year of a paper, read from its citation files.
//!
//! Each source format has a pure parser: text in, `CitationFields` out.
//! `folder::read_citation` lists a paper folder's files and merges them per field.

use crate::styling_html::strip_styling_html;

pub mod bibtex;
pub mod folder;
pub mod front_matter;
pub mod ris;
#[cfg(test)]
pub mod test_folder;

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

/// Joins wrapped lines, collapses whitespace and drops the styling markup that
/// publishers leave in titles (`<scp>`, `<i>`, `<b>`, `<sup>`...; see `styling_html`).
pub fn clean_title(raw: &str) -> String {
    strip_styling_html(raw)
        .text
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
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

    #[test]
    fn clean_title_keeps_prose_that_only_looks_like_a_tag() {
        assert_eq!(clean_title("If a <b then c > d"), "If a <b then c > d");
    }

    #[test]
    fn clean_title_shares_the_body_tag_list() {
        assert_eq!(
            clean_title("A <mark>new</mark> idea<br>again"),
            "A new idea again"
        );
    }

    #[test]
    fn clean_title_handles_comments_like_the_body() {
        assert_eq!(clean_title("A <!-- x <!-- y --> z --> title"), "A title");
        assert_eq!(clean_title("A --> title"), "A --> title");
        assert_eq!(clean_title("A <!-- open <i>t</i>"), "A <!-- open t");
    }
}
