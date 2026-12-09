//! Splits one `paper.md` into sections of typed blocks, ready for packing into
//! passages. Pure: text in, values out; no file or database access.
//!
//! Flow: `split_front_matter` -> `blocks::parse_sections` (headings, fences,
//! formulas, tables; picture text, images and styling HTML dropped) ->
//! `references::drop_references` -> `pack::pack_section`. Markdown problems come
//! back as warnings; the caller decides how to show them.

mod blocks;
mod comments;
mod pack;
mod references;
mod sentences;

use crate::citation::front_matter::split_front_matter;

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

/// One unit of a section. Text is as in the file, lines joined with `\n`, except
/// that styling HTML, comments, images and picture text are removed.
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

/// One searchable piece of a paper. `text` is the paper's own words, cleaned of
/// styling HTML, with no title and no heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    pub section: String,
    pub text: String,
    /// 0, 1, 2... in document order across the paper.
    pub position: usize,
}

/// Something in the markdown that changes how it is read; the user can fix the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownWarning {
    /// 1-based line in the whole file, front matter included.
    pub line: usize,
    pub kind: WarningKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    UnclosedFence,
    UnclosedFormula,
    UnclosedPictureText,
    StrayPictureTextEnd,
    UnclosedComment,
    UnclosedFrontMatter,
    FenceSpansHeading,
    CommentSpansHeading,
}

impl std::fmt::Display for WarningKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message: &str = match self {
            WarningKind::UnclosedFence => "unclosed ``` fence",
            WarningKind::UnclosedFormula => "unclosed $$ formula",
            WarningKind::UnclosedPictureText => "picture text starts but never ends",
            WarningKind::StrayPictureTextEnd => "picture text ends but never started",
            WarningKind::UnclosedComment => "unclosed <!-- comment",
            WarningKind::UnclosedFrontMatter => "front matter opened by --- but never closed",
            WarningKind::CommentSpansHeading => {
                "<!-- comment removes a heading line; check for a stray <!--"
            }
            WarningKind::FenceSpansHeading => {
                "``` fence contains a heading line; check for a stray ```"
            }
        };
        formatter.write_str(message)
    }
}

/// Passages of one paper plus the markdown problems met on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunks {
    pub passages: Vec<Passage>,
    pub warnings: Vec<MarkdownWarning>,
}

/// Splits a paper's markdown into passages. Infallible: any text gives a result.
pub fn split_passages(markdown: &str) -> Chunks {
    let (sections, warnings) = read_sections(markdown);
    let passages: Vec<Passage> = sections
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
        .collect();
    Chunks { passages, warnings }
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
// Only the tests inspect sections; `split_passages` is the production entry.
#[cfg(test)]
pub fn split_sections(markdown: &str) -> Vec<Section> {
    read_sections(markdown).0
}

/// Sections plus warnings in line order. Line numbers count the whole file.
fn read_sections(markdown: &str) -> (Vec<Section>, Vec<MarkdownWarning>) {
    let front_matter = split_front_matter(markdown);
    let body: &str = &markdown[front_matter.body_start..];
    let first_body_line: usize = 1 + markdown[..front_matter.body_start].matches('\n').count();
    let (sections, parse_warnings) = blocks::parse_sections(body, first_body_line);
    let mut warnings: Vec<MarkdownWarning> = Vec::new();
    if front_matter.unclosed {
        warnings.push(MarkdownWarning {
            line: 1,
            kind: WarningKind::UnclosedFrontMatter,
        });
    }
    warnings.extend(parse_warnings);
    warnings.sort_by_key(|warning| warning.line);
    (references::drop_references(sections), warnings)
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
        let passages = split_passages(text).passages;
        let positions: Vec<usize> = passages.iter().map(|p| p.position).collect();
        let sections: Vec<&str> = passages.iter().map(|p| p.section.as_str()).collect();
        assert_eq!(positions, [0, 1, 2]);
        assert_eq!(sections, ["", "A", "B"]);
    }

    #[test]
    fn stored_text_has_no_title_or_section() {
        let text = "---\ntitle: \"Hidden\"\n---\n# Sec\n\nBody 9.\n";
        assert_eq!(
            split_passages(text).passages,
            [Passage {
                section: "Sec".into(),
                text: "Body 9.".into(),
                position: 0,
            }]
        );
    }

    #[test]
    fn heading_without_body_gives_no_passage() {
        assert!(split_passages("# Only heading\n").passages.is_empty());
    }

    #[test]
    fn no_overlap_across_heading() {
        let a = "a".repeat(700);
        let b = "b".repeat(700);
        let c = "c".repeat(700);
        let text = format!("# S1\n\n{a}\n\n{b}\n\n# S2\n\n{c}\n");
        let passages = split_passages(&text).passages;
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

    fn warning(line: usize, kind: WarningKind) -> MarkdownWarning {
        MarkdownWarning { line, kind }
    }

    #[test]
    fn warning_messages_read_for_the_console() {
        assert_eq!(WarningKind::UnclosedFence.to_string(), "unclosed ``` fence");
        assert_eq!(
            WarningKind::UnclosedFormula.to_string(),
            "unclosed $$ formula"
        );
        assert_eq!(
            WarningKind::UnclosedPictureText.to_string(),
            "picture text starts but never ends"
        );
        assert_eq!(
            WarningKind::StrayPictureTextEnd.to_string(),
            "picture text ends but never started"
        );
        assert_eq!(
            WarningKind::UnclosedComment.to_string(),
            "unclosed <!-- comment"
        );
        assert_eq!(
            WarningKind::UnclosedFrontMatter.to_string(),
            "front matter opened by --- but never closed"
        );
    }

    #[test]
    fn warning_line_counts_front_matter() {
        let text = "---\ntitle: T\n---\n# H\n\n```\ncode\n";
        assert_eq!(
            split_passages(text).warnings,
            [warning(6, WarningKind::UnclosedFence)]
        );
    }

    #[test]
    fn unclosed_front_matter_warns_at_line_one() {
        let text = "---\ntitle: T\n\nBody 1.\n";
        assert_eq!(
            split_passages(text).warnings,
            [warning(1, WarningKind::UnclosedFrontMatter)]
        );
    }

    #[test]
    fn bom_does_not_shift_lines_or_hide_front_matter() {
        let text = "\u{feff}---\ntitle: T\n---\n\n```\ncode\n";
        let chunks = split_passages(text);
        assert_eq!(chunks.warnings, [warning(5, WarningKind::UnclosedFence)]);
        assert!(chunks.passages.iter().all(|p| !p.text.contains("title")));
    }

    #[test]
    fn warnings_come_in_line_order() {
        let text = "$$\nx\n## A\n\nText <!-- open\n\n## B\n\n```\nc\n";
        let lines: Vec<usize> = split_passages(text)
            .warnings
            .iter()
            .map(|w| w.line)
            .collect();
        assert_eq!(lines, [1, 5, 9]);
    }

    #[test]
    fn clean_paper_has_no_warnings() {
        assert!(
            split_passages("---\ntitle: T\n---\n# H\n\nBody.\n")
                .warnings
                .is_empty()
        );
    }

    #[test]
    fn size_is_counted_after_html_removal() {
        let markup = format!(
            "<span class=\"{}\">{}</span>",
            "x".repeat(300),
            "a".repeat(700)
        );
        let text = format!("{markup}\n\n{markup}\n");
        let passages = split_passages(&text).passages;
        assert_eq!(passages.len(), 1);
        assert_eq!(
            passages[0].text,
            format!("{}\n\n{}", "a".repeat(700), "a".repeat(700))
        );
    }

    /// Real-library check. Run: `ACSRCH_LIBRARY=<dir> cargo test real_library -- --ignored --nocapture`.
    /// Asserts invariants only; warnings and counts are printed for the reader.
    #[test]
    #[ignore]
    fn real_library() {
        let Ok(library) = std::env::var("ACSRCH_LIBRARY") else {
            println!("skipped: set ACSRCH_LIBRARY to the library folder");
            return;
        };
        let mut problems: Vec<String> = Vec::new();
        let mut warning_lines: Vec<String> = Vec::new();
        let (mut files, mut passages, mut oversize, mut longest) = (0, 0, 0, 0);
        for path in paper_md_paths(std::path::Path::new(&library)) {
            let markdown: String = std::fs::read_to_string(&path).expect("read paper.md");
            let name: String = display_name(&path);
            let chunks: Chunks = split_passages(&markdown);
            files += 1;
            warning_lines.extend(
                chunks
                    .warnings
                    .iter()
                    .map(|warning| format!("{name}:{}: {}", warning.line, warning.kind)),
            );
            for passage in &chunks.passages {
                let length: usize = passage.text.chars().count();
                passages += 1;
                oversize += usize::from(length > TARGET_CHARS);
                longest = longest.max(length);
                problems
                    .extend(passage_problems(passage).map(|problem| format!("{name}: {problem}")));
            }
            problems.extend(
                references_leaks(&markdown, &chunks.passages)
                    .into_iter()
                    .map(|problem| format!("{name}: {problem}")),
            );
        }
        warning_lines.iter().for_each(|line| println!("{line}"));
        println!(
            "files {files} passages {passages} oversize {oversize} max_chars {longest} warnings {}",
            warning_lines.len()
        );
        problems
            .iter()
            .take(20)
            .for_each(|problem| println!("PROBLEM {problem}"));
        assert!(problems.is_empty(), "{} problems", problems.len());
    }

    /// `<folder>/paper.md`, so warnings read the same on every machine.
    fn display_name(path: &std::path::Path) -> String {
        let folder: &str = path
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or("?");
        format!("{folder}/paper.md")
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
        [
            passage
                .text
                .trim()
                .is_empty()
                .then(|| format!("empty passage {}", passage.position)),
            (formula_lines % 2 == 1)
                .then(|| format!("odd $$ lines in passage {}", passage.position)),
            references::is_references_heading(&passage.section)
                .then(|| format!("passage {} sits in a References section", passage.position)),
            has_styling_html_leak(&passage.text)
                .then(|| format!("styling HTML left in passage {}", passage.position)),
        ]
        .into_iter()
        .flatten()
    }

    /// `<br>`, `<sup>` or `<mark>` outside fences, `$$` blocks, inline code and math.
    fn has_styling_html_leak(passage_text: &str) -> bool {
        let (mut in_fence, mut in_formula) = (false, false);
        passage_text.lines().any(|line| {
            let trimmed: &str = line.trim();
            if trimmed.starts_with("```") {
                in_fence = !in_fence;
            } else if trimmed == "$$" {
                in_formula = !in_formula;
            } else if !in_fence && !in_formula {
                let lower: String = line.to_lowercase();
                let names_tag: bool = ["<br", "<sup", "<mark"]
                    .iter()
                    .any(|tag| lower.contains(tag));
                return names_tag && crate::styling_html::strip_styling_html(line).text != line;
            }
            false
        })
    }

    const REFERENCE_PREFIX_CHARS: usize = 40;

    /// Texts that sit inside a References span in the undropped parse but still show
    /// up in a passage. A prefix also found in kept text is skipped: it is a repeat.
    fn references_leaks(markdown: &str, passages: &[Passage]) -> Vec<String> {
        let body_start: usize = split_front_matter(markdown).body_start;
        let (sections, _) = blocks::parse_sections(&markdown[body_start..], 1);
        let flags: Vec<bool> = references::references_flags(&sections);
        let texts_where = |dropped: bool| -> Vec<String> {
            sections
                .iter()
                .zip(&flags)
                .filter(|(_, flag)| **flag == dropped)
                .flat_map(|(section, _)| section.blocks.iter().map(block_text))
                .collect()
        };
        let kept: String = texts_where(false).join("\n");
        let shown: String = passages
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<&str>>()
            .join("\n");
        texts_where(true)
            .iter()
            .map(|text| {
                text.chars()
                    .take(REFERENCE_PREFIX_CHARS)
                    .collect::<String>()
            })
            .filter(|prefix| prefix.chars().count() == REFERENCE_PREFIX_CHARS)
            .filter(|prefix| !kept.contains(prefix.as_str()) && shown.contains(prefix.as_str()))
            .map(|prefix| format!("References text in a passage: {prefix}"))
            .collect()
    }

    fn block_text(block: &Block) -> String {
        match block {
            Block::Paragraph(text) | Block::Formula(text) | Block::Fence(text) => text.clone(),
            Block::Table(rows) => rows.join("\n"),
        }
    }

    #[test]
    fn comment_spanning_heading_message_names_the_cause() {
        assert_eq!(
            WarningKind::CommentSpansHeading.to_string(),
            "<!-- comment removes a heading line; check for a stray <!--"
        );
    }

    #[test]
    fn fence_spanning_heading_message_names_the_cause() {
        assert_eq!(
            WarningKind::FenceSpansHeading.to_string(),
            "``` fence contains a heading line; check for a stray ```"
        );
    }
}
