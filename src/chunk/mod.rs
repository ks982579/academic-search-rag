//! Splits one `paper.md` into sections of typed blocks, ready for packing into
//! passages. Pure: text in, values out; no file or database access.
//!
//! Flow: `body_after_front_matter` -> `blocks::parse_sections` (headings, fences,
//! formulas, tables; picture text and images dropped) -> `references::drop_references`.

mod blocks;
mod references;

use crate::citation::front_matter::body_after_front_matter;

/// Heading text of the section before the first heading.
pub const PREFACE_NAME: &str = "";
/// `level` of the preface section; real headings are 1 to 6.
pub const PREFACE_LEVEL: usize = 0;

/// The text under one heading, up to the next heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Heading text without `*`/`_` wrappers; `PREFACE_NAME` before the first heading.
    pub name: String,
    /// Number of `#` in the heading; `PREFACE_LEVEL` for the preface.
    pub level: usize,
    pub blocks: Vec<Block>,
}

/// One unit of a section. Text is kept verbatim, lines joined with `\n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A blank-line separated block: prose, list or block quote.
    Paragraph(String),
    /// A `$$` ... `$$` block including both delimiter lines; packing attaches it
    /// to the paragraph before it.
    Formula(String),
    /// Consecutive lines starting with `|`, one entry per row line, header and
    /// `|---|` separator row first when the table has them.
    Table(Vec<String>),
    /// A ``` fence including both marker lines.
    Fence(String),
}

/// Sections of a paper's body: no front matter, no References sections.
pub fn split_sections(markdown: &str) -> Vec<Section> {
    let body: &str = body_after_front_matter(markdown);
    references::drop_references(blocks::parse_sections(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_is_not_in_any_section() {
        let text =
            "---\ntitle: \"Hidden 7731\"\nauthor: \"Ann Lee\"\n---\n\n## Intro\n\nVisible 5512.\n";
        let sections = split_sections(text);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "Intro");
        assert_eq!(
            sections[0].blocks,
            [Block::Paragraph("Visible 5512.".into())]
        );
    }

    #[test]
    fn unclosed_front_matter_is_body() {
        let text = "---\ntitle: \"Kept 7731\"\n\nVisible 5512.\n";
        let sections = split_sections(text);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, PREFACE_NAME);
        assert_eq!(
            sections[0].blocks,
            [
                Block::Paragraph("---\ntitle: \"Kept 7731\"".into()),
                Block::Paragraph("Visible 5512.".into())
            ]
        );
    }

    #[test]
    fn references_are_dropped_end_to_end() {
        let text = "# Paper\n\nBody 1.\n\n## **References** \n\nCite 2.\n";
        let sections = split_sections(text);
        let names: Vec<&str> = sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Paper"]);
    }
}
