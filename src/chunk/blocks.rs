//! Line scanner: body text -> sections of typed blocks.
//!
//! Hand-written because the rules are line-shaped: a `$$` block may hold a blank
//! line, and `#` inside a fence is not a heading. Markdown crates get both wrong.

use super::{Block, PREFACE_LEVEL, PREFACE_NAME, Section};

const FENCE_MARKER: &str = "```";
const FORMULA_DELIMITER: &str = "$$";
const TABLE_ROW_START: char = '|';
const PICTURE_START: &str = "<!-- Start of picture text -->";
const PICTURE_END: &str = "<!-- End of picture text -->";
const IMAGE_START: &str = "![";
const IMAGE_TARGET_START: &str = "](";
const MAX_HEADING_LEVEL: usize = 6;
/// Characters trimmed from both ends of heading text: spaces and bold/italic wrappers.
const HEADING_WRAPPERS: [char; 4] = [' ', '\t', '*', '_'];

/// Sections in document order. A preface with no blocks is omitted; a heading
/// with no blocks is kept (the References filter needs its level).
pub fn parse_sections(body: &str) -> Vec<Section> {
    let lines: Vec<&str> = without_noise_lines(body);
    let mut scanner = Scanner::new();
    let mut index: usize = 0;
    while index < lines.len() {
        index = scanner.consume(&lines, index);
    }
    scanner.finish()
}

/// Lines minus picture-text spans and whole-line images. A picture start with no
/// end drops only its own line, so a stray marker cannot eat the rest of the paper.
fn without_noise_lines(body: &str) -> Vec<&str> {
    let lines: Vec<&str> = body.lines().collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut index: usize = 0;
    while index < lines.len() {
        let line: &str = lines[index];
        if line.trim_start().starts_with(PICTURE_START) {
            index = picture_text_end(&lines, index);
        } else {
            if !is_image_line(line) {
                kept.push(line);
            }
            index += 1;
        }
    }
    kept
}

/// Index after the line holding the end marker; `start + 1` when there is none.
fn picture_text_end(lines: &[&str], start: usize) -> usize {
    lines[start..]
        .iter()
        .position(|line| line.contains(PICTURE_END))
        .map_or(start + 1, |offset| start + offset + 1)
}

fn is_image_line(line: &str) -> bool {
    let trimmed: &str = line.trim();
    trimmed.starts_with(IMAGE_START)
        && trimmed.ends_with(')')
        && trimmed.contains(IMAGE_TARGET_START)
}

/// `(level, cleaned text)` of an ATX heading line, else `None`.
fn parse_heading(line: &str) -> Option<(usize, String)> {
    let level: usize = line.chars().take_while(|c| *c == '#').count();
    let rest: &str = &line[level..];
    let is_heading: bool = (1..=MAX_HEADING_LEVEL).contains(&level)
        && (rest.is_empty() || rest.starts_with([' ', '\t']));
    is_heading.then(|| (level, rest.trim_matches(HEADING_WRAPPERS).to_string()))
}

/// Exclusive end of the fence starting at `start`; end of text when never closed.
fn fence_end(lines: &[&str], start: usize) -> usize {
    lines[start + 1..]
        .iter()
        .position(|line| line.trim().starts_with(FENCE_MARKER))
        .map_or(lines.len(), |offset| start + offset + 2)
}

/// Exclusive end of the `$$` block starting at `start`. Unclosed, it stops before a
/// heading that follows a blank line, or at end of text, without trailing blanks.
fn formula_end(lines: &[&str], start: usize) -> usize {
    for index in start + 1..lines.len() {
        if lines[index].trim() == FORMULA_DELIMITER {
            return index + 1;
        }
        let starts_new_section: bool =
            parse_heading(lines[index]).is_some() && lines[index - 1].trim().is_empty();
        if starts_new_section {
            return end_without_trailing_blanks(lines, start, index);
        }
    }
    end_without_trailing_blanks(lines, start, lines.len())
}

fn end_without_trailing_blanks(lines: &[&str], start: usize, end: usize) -> usize {
    let blanks: usize = lines[start..end]
        .iter()
        .rev()
        .take_while(|line| line.trim().is_empty())
        .count();
    end - blanks
}

fn join_lines(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|line| line.trim_end())
        .collect::<Vec<&str>>()
        .join("\n")
}

/// Accumulates blocks into the current section while lines are fed in order.
struct Scanner {
    sections: Vec<Section>,
    current: Section,
    paragraph_lines: Vec<String>,
    table_lines: Vec<String>,
}

impl Scanner {
    fn new() -> Self {
        Scanner {
            sections: Vec::new(),
            current: Section {
                name: PREFACE_NAME.to_string(),
                level: PREFACE_LEVEL,
                blocks: Vec::new(),
            },
            paragraph_lines: Vec::new(),
            table_lines: Vec::new(),
        }
    }

    /// Handles the line at `index`; returns the index of the next unread line.
    fn consume(&mut self, lines: &[&str], index: usize) -> usize {
        let line: &str = lines[index];
        let trimmed: &str = line.trim();
        if trimmed.starts_with(FENCE_MARKER) {
            let end: usize = fence_end(lines, index);
            self.push_block(Block::Fence(join_lines(&lines[index..end])));
            return end;
        }
        if trimmed == FORMULA_DELIMITER {
            let end: usize = formula_end(lines, index);
            self.push_block(Block::Formula(join_lines(&lines[index..end])));
            return end;
        }
        if let Some((level, name)) = parse_heading(line) {
            self.start_section(level, name);
        } else if trimmed.is_empty() {
            self.flush_open_blocks();
        } else if trimmed.starts_with(TABLE_ROW_START) {
            self.flush_paragraph();
            self.table_lines.push(trimmed.to_string());
        } else {
            self.flush_table();
            self.paragraph_lines.push(line.trim_end().to_string());
        }
        index + 1
    }

    fn push_block(&mut self, block: Block) {
        self.flush_open_blocks();
        self.current.blocks.push(block);
    }

    fn start_section(&mut self, level: usize, name: String) {
        self.flush_open_blocks();
        let finished: Section = std::mem::replace(
            &mut self.current,
            Section {
                name,
                level,
                blocks: Vec::new(),
            },
        );
        let is_empty_preface: bool = finished.level == PREFACE_LEVEL && finished.blocks.is_empty();
        if !is_empty_preface {
            self.sections.push(finished);
        }
    }

    fn flush_open_blocks(&mut self) {
        self.flush_paragraph();
        self.flush_table();
    }

    fn flush_paragraph(&mut self) {
        if self.paragraph_lines.is_empty() {
            return;
        }
        let text: String = self.paragraph_lines.join("\n").trim().to_string();
        self.paragraph_lines.clear();
        self.current.blocks.push(Block::Paragraph(text));
    }

    fn flush_table(&mut self) {
        if self.table_lines.is_empty() {
            return;
        }
        let rows: Vec<String> = std::mem::take(&mut self.table_lines);
        self.current.blocks.push(Block::Table(rows));
    }

    fn finish(mut self) -> Vec<Section> {
        self.flush_open_blocks();
        let is_empty_preface: bool =
            self.current.level == PREFACE_LEVEL && self.current.blocks.is_empty();
        if !is_empty_preface {
            self.sections.push(self.current);
        }
        self.sections
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::Block;

    fn paragraph(text: &str) -> Block {
        Block::Paragraph(text.to_string())
    }

    #[test]
    fn heading_starts_section_with_clean_name() {
        let sections = parse_sections("## **3.2 Training** \nAlpha 4410.\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "3.2 Training");
        assert_eq!(sections[0].level, 2);
        assert_eq!(sections[0].blocks, [paragraph("Alpha 4410.")]);
    }

    #[test]
    fn underscore_wrapped_heading_is_cleaned() {
        let sections = parse_sections("### _Method_\nText.\n");
        assert_eq!(sections[0].name, "Method");
        assert_eq!(sections[0].level, 3);
    }

    #[test]
    fn hashes_without_space_are_not_a_heading() {
        let sections = parse_sections("#hashtag 9921\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "");
        assert_eq!(sections[0].blocks, [paragraph("#hashtag 9921")]);
    }

    #[test]
    fn seven_hashes_are_not_a_heading() {
        let sections = parse_sections("####### deep\n");
        assert_eq!(sections[0].name, "");
    }

    #[test]
    fn preface_has_empty_section() {
        let sections = parse_sections("Intro 3301.\n\n# Title\n\nBody 3302.\n");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "");
        assert_eq!(sections[0].level, 0);
        assert_eq!(sections[0].blocks, [paragraph("Intro 3301.")]);
        assert_eq!(sections[1].name, "Title");
    }

    #[test]
    fn no_preface_when_text_starts_with_heading() {
        let sections = parse_sections("# Title\n\nBody.\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "Title");
    }

    #[test]
    fn empty_heading_has_no_blocks() {
        let sections = parse_sections("## Empty\n## Next\nText 6.\n");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "Empty");
        assert!(sections[0].blocks.is_empty());
        assert_eq!(sections[1].blocks, [paragraph("Text 6.")]);
    }

    #[test]
    fn blocks_never_cross_a_heading() {
        let sections = parse_sections("# A\nline one\n## B\nline two\n");
        assert_eq!(sections[0].blocks, [paragraph("line one")]);
        assert_eq!(sections[1].blocks, [paragraph("line two")]);
    }

    #[test]
    fn blank_lines_separate_paragraphs() {
        let sections = parse_sections("First 1.\nsecond line.\n\n\nThird 3.\n");
        assert_eq!(
            sections[0].blocks,
            [paragraph("First 1.\nsecond line."), paragraph("Third 3.")]
        );
    }

    #[test]
    fn hash_inside_fence_is_not_heading() {
        let text = "# Real\n\n```\n# not a heading 8801\n### nor this\n```\n\nAfter 8802.\n";
        let sections = parse_sections(text);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "Real");
        assert_eq!(
            sections[0].blocks,
            [
                Block::Fence("```\n# not a heading 8801\n### nor this\n```".into()),
                paragraph("After 8802."),
            ]
        );
    }

    #[test]
    fn fence_with_blank_lines_is_one_block() {
        let text = "```python\nx = 1\n\n\ny = 2\n```\n";
        let sections = parse_sections(text);
        assert_eq!(
            sections[0].blocks,
            [Block::Fence("```python\nx = 1\n\n\ny = 2\n```".into())]
        );
    }

    #[test]
    fn unclosed_fence_runs_to_end() {
        let sections = parse_sections("```\n# inside 77\n\ntail 78\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(
            sections[0].blocks,
            [Block::Fence("```\n# inside 77\n\ntail 78".into())]
        );
    }

    #[test]
    fn list_and_quote_are_one_paragraph_each() {
        let text = "- item 51\n- item 52\n\n> quote 53\n> quote 54\n";
        let sections = parse_sections(text);
        assert_eq!(
            sections[0].blocks,
            [
                paragraph("- item 51\n- item 52"),
                paragraph("> quote 53\n> quote 54")
            ]
        );
    }

    #[test]
    fn formula_is_its_own_block() {
        let text = "Before 11.\n\n$$\nx = 17\n$$\n\nAfter 12.\n";
        let sections = parse_sections(text);
        assert_eq!(
            sections[0].blocks,
            [
                paragraph("Before 11."),
                Block::Formula("$$\nx = 17\n$$".into()),
                paragraph("After 12."),
            ]
        );
    }

    #[test]
    fn formula_directly_after_paragraph_line_splits_it() {
        let sections = parse_sections("Before 11.\n$$\nx = 17\n$$\nAfter 12.\n");
        assert_eq!(
            sections[0].blocks,
            [
                paragraph("Before 11."),
                Block::Formula("$$\nx = 17\n$$".into()),
                paragraph("After 12."),
            ]
        );
    }

    #[test]
    fn consecutive_formulas_are_separate_blocks() {
        let sections = parse_sections("$$\na = 1\n$$\n\n$$\nb = 2\n$$\n");
        assert_eq!(
            sections[0].blocks,
            [
                Block::Formula("$$\na = 1\n$$".into()),
                Block::Formula("$$\nb = 2\n$$".into()),
            ]
        );
    }

    #[test]
    fn formula_with_blank_line_inside_stays_whole() {
        let sections = parse_sections("$$\na = 1\n\nb = 2\n$$\n");
        assert_eq!(
            sections[0].blocks,
            [Block::Formula("$$\na = 1\n\nb = 2\n$$".into())]
        );
    }

    #[test]
    fn dollar_pair_inside_a_line_is_not_a_delimiter() {
        let sections = parse_sections("Scores $61.47$$F_{0.5}$ here.\n\nNext 9.\n");
        assert_eq!(
            sections[0].blocks,
            [
                paragraph("Scores $61.47$$F_{0.5}$ here."),
                paragraph("Next 9.")
            ]
        );
    }

    #[test]
    fn unclosed_formula_stops_before_heading() {
        let text = "$$\nx = 17\n\n## Next\n\nBody 18.\n";
        let sections = parse_sections(text);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].blocks, [Block::Formula("$$\nx = 17".into())]);
        assert_eq!(sections[1].name, "Next");
        assert_eq!(sections[1].blocks, [paragraph("Body 18.")]);
    }

    #[test]
    fn unclosed_formula_runs_to_end_of_file() {
        let sections = parse_sections("$$\nx = 17\ny = 18\n");
        assert_eq!(
            sections[0].blocks,
            [Block::Formula("$$\nx = 17\ny = 18".into())]
        );
    }

    #[test]
    fn table_lines_are_one_block() {
        let text = "| h1 | h2 |\n|---|---|\n| 31 | 32 |\n\nAfter 33.\n";
        let sections = parse_sections(text);
        assert_eq!(
            sections[0].blocks,
            [
                Block::Table(vec![
                    "| h1 | h2 |".into(),
                    "|---|---|".into(),
                    "| 31 | 32 |".into()
                ]),
                paragraph("After 33."),
            ]
        );
    }

    #[test]
    fn table_right_after_paragraph_line_is_separate() {
        let sections = parse_sections("Caption 41.\n| a | b |\n|---|---|\nTail 42.\n");
        assert_eq!(
            sections[0].blocks,
            [
                paragraph("Caption 41."),
                Block::Table(vec!["| a | b |".into(), "|---|---|".into()]),
                paragraph("Tail 42."),
            ]
        );
    }

    #[test]
    fn picture_text_and_images_dropped() {
        let text = "Before 61.\n\n<!-- Start of picture text -->\nFear Hl<br>\n\nOCR junk 62<br><!-- End of picture text -->\n\n![](images/p-0001.png)\n![Figure 1: caption 63](images/p-0002.png)\n\nAfter 64.\n";
        let sections = parse_sections(text);
        assert_eq!(
            sections[0].blocks,
            [paragraph("Before 61."), paragraph("After 64.")]
        );
    }

    #[test]
    fn one_line_picture_text_dropped() {
        let text =
            "A 1.\n<!-- Start of picture text -->(a) (b)<br><!-- End of picture text -->\nB 2.\n";
        let sections = parse_sections(text);
        assert_eq!(sections[0].blocks, [paragraph("A 1.\nB 2.")]);
    }

    #[test]
    fn unclosed_picture_start_drops_only_its_line() {
        let text = "<!-- Start of picture text -->\nKept 71.\n";
        let sections = parse_sections(text);
        assert_eq!(sections[0].blocks, [paragraph("Kept 71.")]);
    }

    #[test]
    fn crlf_lines_are_handled() {
        let sections = parse_sections("## Head\r\nOne 1.\r\n\r\nTwo 2.\r\n");
        assert_eq!(sections[0].name, "Head");
        assert_eq!(
            sections[0].blocks,
            [paragraph("One 1."), paragraph("Two 2.")]
        );
    }

    #[test]
    fn empty_text_gives_no_sections() {
        assert!(parse_sections("").is_empty());
        assert!(parse_sections("\n\n").is_empty());
    }
}
