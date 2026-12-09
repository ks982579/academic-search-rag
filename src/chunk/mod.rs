//! Splits one `paper.md` into sections of typed blocks, ready for packing into
//! passages. Pure: text in, values out; no file or database access.
//!
//! Flow: `body_after_front_matter` -> `blocks::parse_sections` (headings, fences,
//! formulas, tables; picture text and images dropped) -> `references::drop_references`.

mod blocks;
mod pack;
mod references;
mod sentences;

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

/// Passage size goal in Unicode chars. Atomic pieces (a sentence, a table row, a
/// formula with its paragraph) may exceed it rather than be cut.
pub const TARGET_CHARS: usize = 1_500;

/// One searchable piece of a paper. `text` is verbatim: no title, no heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub section: String,
    pub text: String,
    /// 0, 1, 2... in document order across the paper.
    pub position: usize,
}

/// Splits a paper's markdown into passages. Infallible: any text gives a result.
pub fn split_passages(markdown: &str) -> Vec<Passage> {
    split_sections(markdown)
        .iter()
        .flat_map(|section| {
            pack::pack_section(section)
                .into_iter()
                .map(|text| (section.name.clone(), text))
        })
        .enumerate()
        .map(|(position, (section, text))| Passage {
            section,
            text,
            position,
        })
        .collect()
}

/// Text sent to the embedding model: title, section, then the passage. The prefix
/// lives here only, so stored `text` stays clean for display and keyword search.
pub fn embedding_input(title: &str, passage: &Passage) -> String {
    if passage.section.is_empty() {
        format!("{title}\n\n{}", passage.text)
    } else {
        format!("{title}\n{}\n\n{}", passage.section, passage.text)
    }
}

/// Sections of a paper's body: no front matter, no References sections.
pub fn split_sections(markdown: &str) -> Vec<Section> {
    let body: &str = body_after_front_matter(markdown);
    references::drop_references(blocks::parse_sections(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(section: &str, text: &str) -> Passage {
        Passage {
            section: section.to_string(),
            text: text.to_string(),
            position: 0,
        }
    }

    #[test]
    fn embedding_input_has_title_and_section() {
        let input = embedding_input("Title 41", &passage("3.2 Training", "Body 42."));
        assert_eq!(input, "Title 41\n3.2 Training\n\nBody 42.");
    }

    #[test]
    fn embedding_input_without_section() {
        let input = embedding_input("Title 41", &passage("", "Body 42."));
        assert_eq!(input, "Title 41\n\nBody 42.");
    }

    #[test]
    fn positions_count_from_zero_across_sections() {
        let text = "Pre 1.\n\n# A\n\nOne 2.\n\n# B\n\nTwo 3.\n";
        let passages = split_passages(text);
        let positions: Vec<usize> = passages.iter().map(|p| p.position).collect();
        let sections: Vec<&str> = passages.iter().map(|p| p.section.as_str()).collect();
        assert_eq!(positions, [0, 1, 2]);
        assert_eq!(sections, ["", "A", "B"]);
    }

    #[test]
    fn stored_text_has_no_title_or_section() {
        let text = "---\ntitle: \"Hidden\"\n---\n# Sec\n\nBody 9.\n";
        assert_eq!(
            split_passages(text),
            [Passage {
                section: "Sec".into(),
                text: "Body 9.".into(),
                position: 0,
            }]
        );
    }

    #[test]
    fn heading_without_body_gives_no_passage() {
        assert!(split_passages("# Only heading\n").is_empty());
    }

    #[test]
    fn no_overlap_across_heading() {
        let a = "a".repeat(700);
        let b = "b".repeat(700);
        let c = "c".repeat(700);
        let text = format!("# S1\n\n{a}\n\n{b}\n\n# S2\n\n{c}\n");
        let passages = split_passages(&text);
        assert_eq!(passages.len(), 2);
        assert_eq!(passages[1].text, c);
    }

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

    /// Real-library check. Run: `ACSRCH_LIBRARY=<dir> cargo test real_library -- --ignored --nocapture`.
    /// Asserts invariants only; counts are printed for the reader to judge the sentence rule.
    #[test]
    #[ignore]
    fn real_library() {
        let Ok(library) = std::env::var("ACSRCH_LIBRARY") else {
            println!("skipped: set ACSRCH_LIBRARY to the library folder");
            return;
        };
        let mut problems: Vec<String> = Vec::new();
        let (mut files, mut passages, mut oversize, mut longest) = (0, 0, 0, 0);
        for path in paper_md_paths(std::path::Path::new(&library)) {
            let markdown: String = std::fs::read_to_string(&path).expect("read paper.md");
            files += 1;
            for passage in split_passages(&markdown) {
                let length: usize = passage.text.chars().count();
                passages += 1;
                oversize += usize::from(length > TARGET_CHARS);
                longest = longest.max(length);
                problems
                    .extend(passage_problems(&passage).map(|p| format!("{}: {p}", path.display())));
            }
        }
        println!("files {files} passages {passages} oversize {oversize} max_chars {longest}");
        problems
            .iter()
            .take(20)
            .for_each(|problem| println!("PROBLEM {problem}"));
        assert!(problems.is_empty(), "{} problems", problems.len());
    }

    fn paper_md_paths(library: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(library)
            .expect("read library")
            .filter_map(|entry| Some(entry.ok()?.path().join("paper.md")))
            .filter(|path| path.is_file())
            .collect();
        paths.sort();
        paths
    }

    fn passage_problems(passage: &Passage) -> impl Iterator<Item = String> {
        let lines: Vec<&str> = passage.text.lines().collect();
        let formula_lines: usize = lines.iter().filter(|line| line.trim() == "$$").count();
        let has_references_heading: bool = lines.iter().any(|line| {
            let name: &str = line.trim_start_matches('#');
            line.starts_with('#') && references::is_references_heading(name.trim())
        });
        [
            passage
                .text
                .trim()
                .is_empty()
                .then(|| "empty passage".to_string()),
            (formula_lines % 2 == 1)
                .then(|| format!("odd $$ lines in passage {}", passage.position)),
            has_references_heading
                .then(|| format!("references heading in passage {}", passage.position)),
        ]
        .into_iter()
        .flatten()
    }
}
