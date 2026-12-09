//! Line scanner: body text -> sections of typed blocks, plus warnings.
//!
//! Hand-written because the rules are line-shaped: a `$$` block may hold a blank
//! line, and `#` inside a fence is not a heading. Markdown crates get both wrong.
//! Styling HTML is removed from paragraphs, table rows and headings only.

use super::{Block, MarkdownWarning, PREFACE_LEVEL, PREFACE_NAME, Section, WarningKind};
use crate::styling_html::strip_styling_html;

use super::comments::remove_comments;

const FENCE_MARKER: &str = "```";
pub(super) const FORMULA_DELIMITER: &str = "$$";
const TABLE_ROW_START: char = '|';
const PICTURE_START: &str = "<!-- Start of picture text -->";
const PICTURE_END: &str = "<!-- End of picture text -->";
const IMAGE_START: &str = "![";
const IMAGE_TARGET_START: &str = "](";
const MAX_HEADING_LEVEL: usize = 6;
/// Characters trimmed from both ends of heading text: spaces and bold/italic wrappers.
const HEADING_WRAPPERS: [char; 4] = [' ', '\t', '*', '_'];
const LINE_SEPARATOR: &str = "\n";

/// One source line with its 1-based number in the whole file. Noise removal drops
/// lines, so the number cannot be the index.
#[derive(Clone)]
pub(super) struct Line {
    pub(super) number: usize,
    pub(super) text: String,
    /// Text left over from an image line: always paragraph text, never a heading,
    /// table row, fence or formula, whatever it starts with.
    pub(super) is_caption: bool,
}

/// Sections in document order. A preface with no blocks is omitted; a heading
/// with no blocks is kept (the References filter needs its level). `first_line` is
/// the file line number of the first line of `body`.
pub fn parse_sections(body: &str, first_line: usize) -> (Vec<Section>, Vec<MarkdownWarning>) {
    let (lines, mut warnings): (Vec<Line>, Vec<MarkdownWarning>) =
        without_noise_lines(body, first_line);
    let (lines, comment_warnings): (Vec<Line>, Vec<MarkdownWarning>) = remove_comments(lines);
    warnings.extend(comment_warnings);
    let mut scanner = Scanner::new();
    let mut index: usize = 0;
    while index < lines.len() {
        index = scanner.consume(&lines, index);
    }
    let (sections, scanner_warnings) = scanner.finish();
    warnings.extend(scanner_warnings);
    (sections, warnings)
}

fn warning(line: usize, kind: WarningKind) -> MarkdownWarning {
    MarkdownWarning { line, kind }
}

/// Lines minus picture-text spans and images. A picture start with no end of its own
/// drops only its line, so a stray marker cannot eat the rest of the paper.
fn without_noise_lines(body: &str, first_line: usize) -> (Vec<Line>, Vec<MarkdownWarning>) {
    let lines: Vec<Line> = body
        .lines()
        .enumerate()
        .map(|(offset, text)| Line {
            number: first_line + offset,
            text: text.to_string(),
            is_caption: false,
        })
        .collect();
    let mut kept: Vec<Line> = Vec::new();
    let mut warnings: Vec<MarkdownWarning> = Vec::new();
    let mut index: usize = 0;
    while index < lines.len() {
        let line: &Line = &lines[index];
        if line.text.trim_start().starts_with(PICTURE_START) {
            index = match picture_text_end(&lines, index) {
                Some(end) => end,
                None => {
                    warnings.push(warning(line.number, WarningKind::UnclosedPictureText));
                    index + 1
                }
            };
            continue;
        }
        if line.text.contains(PICTURE_END) {
            warnings.push(warning(line.number, WarningKind::StrayPictureTextEnd));
        }
        match image_remainder(&line.text) {
            Some("") => {}
            Some(caption) => kept.push(Line {
                number: line.number,
                text: caption.to_string(),
                is_caption: true,
            }),
            None => kept.push(line.clone()),
        }
        index += 1;
    }
    (kept, warnings)
}

/// Index after the line holding the span's end marker. `None` when another start
/// marker or the end of text comes first.
fn picture_text_end(lines: &[Line], start: usize) -> Option<usize> {
    for (index, line) in lines.iter().enumerate().skip(start) {
        let starts_another_span: bool =
            index > start && line.text.trim_start().starts_with(PICTURE_START);
        if starts_another_span {
            return None;
        }
        if line.text.contains(PICTURE_END) {
            return Some(index + 1);
        }
    }
    None
}

/// Text after a leading `![alt](target)`, trimmed; `None` when the line does not
/// start with an image. The target may hold balanced parentheses.
fn image_remainder(line: &str) -> Option<&str> {
    let trimmed: &str = line.trim();
    let after_start: &str = trimmed.strip_prefix(IMAGE_START)?;
    let target_start: usize = after_start.find(IMAGE_TARGET_START)? + IMAGE_TARGET_START.len();
    let mut depth: usize = 1;
    for (offset, character) in after_start[target_start..].char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(after_start[target_start + offset + 1..].trim());
        }
    }
    None
}

/// `(level, text)` of an ATX heading line, else `None`. The text is raw: wrappers
/// and HTML are cleaned when the section starts.
fn parse_heading(line: &str) -> Option<(usize, &str)> {
    let level: usize = line.chars().take_while(|c| *c == '#').count();
    let rest: &str = &line[level..];
    let is_heading: bool = (1..=MAX_HEADING_LEVEL).contains(&level)
        && (rest.is_empty() || rest.starts_with([' ', '\t']));
    is_heading.then_some((level, rest))
}

pub(super) fn is_heading(line: &Line) -> bool {
    parse_heading(&line.text).is_some()
}

/// Exclusive end of the block starting at `start` and whether it was closed. A
/// fence closes at the next fence line anywhere ahead (code may hold `#` lines).
pub(super) fn fence_end(lines: &[Line], start: usize) -> (usize, bool) {
    let closing: Option<usize> = lines[start + 1..]
        .iter()
        .position(|line| line.text.trim().starts_with(FENCE_MARKER));
    match closing {
        Some(offset) => (start + offset + 2, true),
        None => (unclosed_end(lines, start), false),
    }
}

/// Exclusive end of the `$$` block starting at `start`. Maths holds no heading, so
/// a heading before the closing `$$` means the block was never closed.
pub(super) fn formula_end(lines: &[Line], start: usize) -> (usize, bool) {
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        if line.text.trim() == FORMULA_DELIMITER {
            return (index + 1, true);
        }
        if is_heading(line) {
            return (end_without_trailing_blanks(lines, start, index), false);
        }
    }
    (
        end_without_trailing_blanks(lines, start, lines.len()),
        false,
    )
}

/// End of an unclosed block: before the next heading, else end of text.
fn unclosed_end(lines: &[Line], start: usize) -> usize {
    let heading: Option<usize> = lines[start + 1..]
        .iter()
        .position(is_heading)
        .map(|offset| start + 1 + offset);
    end_without_trailing_blanks(lines, start, heading.unwrap_or(lines.len()))
}

fn end_without_trailing_blanks(lines: &[Line], start: usize, end: usize) -> usize {
    let blanks: usize = lines[start..end]
        .iter()
        .rev()
        .take_while(|line| line.text.trim().is_empty())
        .count();
    end - blanks
}

fn join_lines(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| line.text.trim_end())
        .collect::<Vec<&str>>()
        .join(LINE_SEPARATOR)
}

/// Accumulates blocks into the current section while lines are fed in order.
struct Scanner {
    sections: Vec<Section>,
    current: Section,
    paragraph_lines: Vec<String>,
    table_lines: Vec<String>,
    warnings: Vec<MarkdownWarning>,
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
            warnings: Vec::new(),
        }
    }

    /// Handles the line at `index`; returns the index of the next unread line.
    fn consume(&mut self, lines: &[Line], index: usize) -> usize {
        let line: &Line = &lines[index];
        if line.is_caption {
            self.push_paragraph_line(&line.text);
            return index + 1;
        }
        let trimmed: &str = line.text.trim();
        if trimmed.starts_with(FENCE_MARKER) {
            let (end, closed) = fence_end(lines, index);
            if closed && lines[index + 1..end - 1].iter().any(is_heading) {
                self.warnings
                    .push(warning(line.number, WarningKind::FenceSpansHeading));
            }
            self.push_delimited(
                lines,
                index,
                end,
                closed,
                WarningKind::UnclosedFence,
                Block::Fence,
            );
            return end;
        }
        if trimmed == FORMULA_DELIMITER {
            let (end, closed) = formula_end(lines, index);
            self.push_delimited(
                lines,
                index,
                end,
                closed,
                WarningKind::UnclosedFormula,
                Block::Formula,
            );
            return end;
        }
        if let Some((level, raw_name)) = parse_heading(&line.text) {
            self.start_section(level, raw_name);
            return index + 1;
        }
        let text: &str = &line.text;
        let trimmed: &str = text.trim();
        if trimmed.is_empty() {
            self.flush_open_blocks();
        } else if trimmed.starts_with(TABLE_ROW_START) {
            self.flush_paragraph();
            let row: String = self.clean_one_line(trimmed);
            self.table_lines.push(row);
        } else {
            self.push_paragraph_line(text);
        }
        index + 1
    }

    fn push_paragraph_line(&mut self, text: &str) {
        self.flush_table();
        self.paragraph_lines.push(text.trim_end().to_string());
    }

    fn push_delimited(
        &mut self,
        lines: &[Line],
        start: usize,
        end: usize,
        closed: bool,
        unclosed_kind: WarningKind,
        make_block: fn(String) -> Block,
    ) {
        if !closed {
            self.warnings
                .push(warning(lines[start].number, unclosed_kind));
        }
        self.push_block(make_block(join_lines(&lines[start..end])));
    }

    fn push_block(&mut self, block: Block) {
        self.flush_open_blocks();
        self.current.blocks.push(block);
    }

    /// Cleans styling HTML from one line (table row or heading). Comments are gone
    /// already (`comments::remove_comments`), so no warning is needed here.
    fn clean_one_line(&self, text: &str) -> String {
        strip_styling_html(text).text
    }

    fn start_section(&mut self, level: usize, raw_name: &str) {
        self.flush_open_blocks();
        let cleaned: String = self.clean_one_line(raw_name);
        let name: String = cleaned.trim_matches(HEADING_WRAPPERS).to_string();
        let finished: Section = std::mem::replace(
            &mut self.current,
            Section {
                name,
                level,
                blocks: Vec::new(),
            },
        );
        if !is_empty_preface(&finished) {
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
        let raw: String = self.paragraph_lines.join(LINE_SEPARATOR);
        self.paragraph_lines.clear();
        let cleaned: String = strip_styling_html(&raw).text;
        let text: &str = cleaned.trim();
        if !text.is_empty() {
            self.current.blocks.push(Block::Paragraph(text.to_string()));
        }
    }

    fn flush_table(&mut self) {
        if self.table_lines.is_empty() {
            return;
        }
        let rows: Vec<String> = std::mem::take(&mut self.table_lines);
        self.current.blocks.push(Block::Table(rows));
    }

    fn finish(mut self) -> (Vec<Section>, Vec<MarkdownWarning>) {
        self.flush_open_blocks();
        if !is_empty_preface(&self.current) {
            self.sections.push(self.current);
        }
        (self.sections, self.warnings)
    }
}

fn is_empty_preface(section: &Section) -> bool {
    section.level == PREFACE_LEVEL && section.blocks.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::{Block, WarningKind};

    fn parse(body: &str) -> Vec<Section> {
        parse_sections(body, 1).0
    }

    fn parse_warnings(body: &str) -> Vec<(usize, WarningKind)> {
        parse_sections(body, 1)
            .1
            .into_iter()
            .map(|warning| (warning.line, warning.kind))
            .collect()
    }

    fn paragraph(text: &str) -> Block {
        Block::Paragraph(text.to_string())
    }

    #[test]
    fn heading_starts_section_with_clean_name() {
        let sections = parse("## **3.2 Training** \nAlpha 4410.\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "3.2 Training");
        assert_eq!(sections[0].level, 2);
        assert_eq!(sections[0].blocks, [paragraph("Alpha 4410.")]);
    }

    #[test]
    fn underscore_wrapped_heading_is_cleaned() {
        let sections = parse("### _Method_\nText.\n");
        assert_eq!(sections[0].name, "Method");
        assert_eq!(sections[0].level, 3);
    }

    #[test]
    fn hashes_without_space_are_not_a_heading() {
        let sections = parse("#hashtag 9921\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "");
        assert_eq!(sections[0].blocks, [paragraph("#hashtag 9921")]);
    }

    #[test]
    fn seven_hashes_are_not_a_heading() {
        let sections = parse("####### deep\n");
        assert_eq!(sections[0].name, "");
    }

    #[test]
    fn preface_has_empty_section() {
        let sections = parse("Intro 3301.\n\n# Title\n\nBody 3302.\n");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "");
        assert_eq!(sections[0].level, 0);
        assert_eq!(sections[0].blocks, [paragraph("Intro 3301.")]);
        assert_eq!(sections[1].name, "Title");
    }

    #[test]
    fn no_preface_when_text_starts_with_heading() {
        let sections = parse("# Title\n\nBody.\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name, "Title");
    }

    #[test]
    fn empty_heading_has_no_blocks() {
        let sections = parse("## Empty\n## Next\nText 6.\n");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "Empty");
        assert!(sections[0].blocks.is_empty());
        assert_eq!(sections[1].blocks, [paragraph("Text 6.")]);
    }

    #[test]
    fn blocks_never_cross_a_heading() {
        let sections = parse("# A\nline one\n## B\nline two\n");
        assert_eq!(sections[0].blocks, [paragraph("line one")]);
        assert_eq!(sections[1].blocks, [paragraph("line two")]);
    }

    #[test]
    fn blank_lines_separate_paragraphs() {
        let sections = parse("First 1.\nsecond line.\n\n\nThird 3.\n");
        assert_eq!(
            sections[0].blocks,
            [paragraph("First 1.\nsecond line."), paragraph("Third 3.")]
        );
    }

    #[test]
    fn hash_inside_fence_is_not_heading() {
        let text = "# Real\n\n```\n# not a heading 8801\n### nor this\n```\n\nAfter 8802.\n";
        let sections = parse(text);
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
        let sections = parse(text);
        assert_eq!(
            sections[0].blocks,
            [Block::Fence("```python\nx = 1\n\n\ny = 2\n```".into())]
        );
    }

    #[test]
    fn unclosed_fence_runs_to_end() {
        let sections = parse("```\ncode 77\n\ntail 78\n");
        assert_eq!(sections.len(), 1);
        assert_eq!(
            sections[0].blocks,
            [Block::Fence("```\ncode 77\n\ntail 78".into())]
        );
    }

    #[test]
    fn list_and_quote_are_one_paragraph_each() {
        let text = "- item 51\n- item 52\n\n> quote 53\n> quote 54\n";
        let sections = parse(text);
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
        let sections = parse(text);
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
        let sections = parse("Before 11.\n$$\nx = 17\n$$\nAfter 12.\n");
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
        let sections = parse("$$\na = 1\n$$\n\n$$\nb = 2\n$$\n");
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
        let sections = parse("$$\na = 1\n\nb = 2\n$$\n");
        assert_eq!(
            sections[0].blocks,
            [Block::Formula("$$\na = 1\n\nb = 2\n$$".into())]
        );
    }

    #[test]
    fn dollar_pair_inside_a_line_is_not_a_delimiter() {
        let sections = parse("Scores $61.47$$F_{0.5}$ here.\n\nNext 9.\n");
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
        let sections = parse(text);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].blocks, [Block::Formula("$$\nx = 17".into())]);
        assert_eq!(sections[1].name, "Next");
        assert_eq!(sections[1].blocks, [paragraph("Body 18.")]);
    }

    #[test]
    fn unclosed_formula_runs_to_end_of_file() {
        let sections = parse("$$\nx = 17\ny = 18\n");
        assert_eq!(
            sections[0].blocks,
            [Block::Formula("$$\nx = 17\ny = 18".into())]
        );
    }

    #[test]
    fn table_lines_are_one_block() {
        let text = "| h1 | h2 |\n|---|---|\n| 31 | 32 |\n\nAfter 33.\n";
        let sections = parse(text);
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
        let sections = parse("Caption 41.\n| a | b |\n|---|---|\nTail 42.\n");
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
        let sections = parse(text);
        assert_eq!(
            sections[0].blocks,
            [paragraph("Before 61."), paragraph("After 64.")]
        );
    }

    #[test]
    fn one_line_picture_text_dropped() {
        let text =
            "A 1.\n<!-- Start of picture text -->(a) (b)<br><!-- End of picture text -->\nB 2.\n";
        let sections = parse(text);
        assert_eq!(sections[0].blocks, [paragraph("A 1.\nB 2.")]);
    }

    #[test]
    fn unclosed_picture_start_drops_only_its_line() {
        let text = "<!-- Start of picture text -->\nKept 71.\n";
        let sections = parse(text);
        assert_eq!(sections[0].blocks, [paragraph("Kept 71.")]);
    }

    #[test]
    fn crlf_lines_are_handled() {
        let sections = parse("## Head\r\nOne 1.\r\n\r\nTwo 2.\r\n");
        assert_eq!(sections[0].name, "Head");
        assert_eq!(
            sections[0].blocks,
            [paragraph("One 1."), paragraph("Two 2.")]
        );
    }

    #[test]
    fn empty_text_gives_no_sections() {
        assert!(parse("").is_empty());
        assert!(parse("\n\n").is_empty());
    }

    #[test]
    fn unclosed_fence_warns_at_opening_line() {
        let text = "Text 1.\n\n```\ncode 2\n";
        assert_eq!(parse_warnings(text), [(3, WarningKind::UnclosedFence)]);
    }

    #[test]
    fn lone_closing_fence_is_an_unclosed_fence() {
        assert_eq!(
            parse_warnings("Text 1.\n```\n"),
            [(2, WarningKind::UnclosedFence)]
        );
    }

    #[test]
    fn unclosed_fence_stops_at_heading() {
        let sections = parse("```\ncode 61\n## Next\nBody 62\n");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].blocks, [Block::Fence("```\ncode 61".into())]);
        assert_eq!(sections[1].name, "Next");
        assert_eq!(sections[1].blocks, [paragraph("Body 62")]);
    }

    #[test]
    fn unclosed_formula_stops_at_heading_without_blank_line() {
        let sections = parse("$$\nx = 17\n## Next\nBody 18\n");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].blocks, [Block::Formula("$$\nx = 17".into())]);
        assert_eq!(sections[1].blocks, [paragraph("Body 18")]);
    }

    #[test]
    fn unclosed_formula_warns_at_opening_line() {
        let text = "Text 1.\n\n$$\nx = 17\n\n## Next\n";
        assert_eq!(parse_warnings(text), [(3, WarningKind::UnclosedFormula)]);
    }

    #[test]
    fn well_formed_markdown_has_no_warnings() {
        let text = "# A\n\n```\nc\n```\n\n$$\nx\n$$\n\n<!-- Start of picture text -->\nocr<!-- End of picture text -->\n";
        assert_eq!(parse_warnings(text), []);
    }

    #[test]
    fn picture_start_without_end_does_not_reach_later_span() {
        let text = "<!-- Start of picture text -->\nKept 71.\n\n<!-- Start of picture text -->\nDrop 72<!-- End of picture text -->\n\nTail 73\n";
        let sections = parse(text);
        assert_eq!(
            sections[0].blocks,
            [paragraph("Kept 71."), paragraph("Tail 73")]
        );
        assert_eq!(
            parse_warnings(text),
            [(1, WarningKind::UnclosedPictureText)]
        );
    }

    #[test]
    fn stray_picture_end_warns_and_its_marker_goes() {
        let text = "Text 1.\n\nOCR 2<!-- End of picture text -->\n\nNext 3.\n";
        assert_eq!(
            parse_warnings(text),
            [(3, WarningKind::StrayPictureTextEnd)]
        );
        assert_eq!(
            parse(text)[0].blocks,
            [
                paragraph("Text 1."),
                paragraph("OCR 2"),
                paragraph("Next 3.")
            ]
        );
    }

    #[test]
    fn image_line_keeps_its_caption() {
        let sections = parse("![](images/a.png) Figure 1 caption (x)\n\n![a](images/b(1).png)\n");
        assert_eq!(sections[0].blocks, [paragraph("Figure 1 caption (x)")]);
    }

    #[test]
    fn warning_lines_count_the_whole_file() {
        let text = "![](a.png)\n<!-- Start of picture text -->\nocr<!-- End of picture text -->\n```\ncode\n";
        let (_, warnings) = parse_sections(text, 10);
        let lines: Vec<usize> = warnings.iter().map(|warning| warning.line).collect();
        assert_eq!(lines, [13]);
    }

    #[test]
    fn unclosed_comment_warns_and_keeps_text() {
        let text = "Line one.\nBefore <!-- never closed\nafter 5\n";
        assert_eq!(parse_warnings(text), [(2, WarningKind::UnclosedComment)]);
        assert_eq!(
            parse(text)[0].blocks,
            [paragraph("Line one.\nBefore <!-- never closed\nafter 5")]
        );
    }

    #[test]
    fn comment_and_styling_tags_removed_from_paragraphs() {
        let sections = parse("Keep<!-- note --> x<sup>2</sup> a<br>b <b>bold</b>.\n");
        assert_eq!(sections[0].blocks, [paragraph("Keep x2 a b bold.")]);
    }

    #[test]
    fn styling_tags_removed_from_table_rows() {
        let sections = parse("| a<br>b | <i>c</i> |\n|---|---|\n| 1 | <sub>2</sub> |\n");
        assert_eq!(
            sections[0].blocks,
            [Block::Table(vec![
                "| a b | c |".into(),
                "|---|---|".into(),
                "| 1 | 2 |".into()
            ])]
        );
    }

    #[test]
    fn html_in_fences_and_formulas_is_kept() {
        let text = "```\n<div>x</div>\n```\n\n$$\na<b>c\n$$\n\nUse `<strong>` and <b>this</b>.\n";
        assert_eq!(
            parse(text)[0].blocks,
            [
                Block::Fence("```\n<div>x</div>\n```".into()),
                Block::Formula("$$\na<b>c\n$$".into()),
                paragraph("Use `<strong>` and this."),
            ]
        );
    }

    #[test]
    fn heading_text_loses_styling_tags() {
        assert_eq!(parse("## Intro<sup>1</sup>\nBody.\n")[0].name, "Intro1");
    }

    #[test]
    fn paragraph_that_is_only_markup_is_dropped() {
        let sections = parse("<br>\n\nNext 9.\n");
        assert_eq!(sections[0].blocks, [paragraph("Next 9.")]);
    }

    #[test]
    fn comment_across_blank_line_is_removed_whole() {
        let text = "Before <!-- start\n\nhidden 5\n\nend -->after.\n\nNext 9.\n";
        assert_eq!(parse_warnings(text), []);
        assert_eq!(
            parse(text)[0].blocks,
            [paragraph("Before after."), paragraph("Next 9.")]
        );
    }

    #[test]
    fn lines_after_a_multi_line_comment_keep_their_numbers() {
        let text = "A <!-- open\n\nhidden\n-->\n\n```\ncode\n";
        assert_eq!(parse_warnings(text), [(6, WarningKind::UnclosedFence)]);
    }

    #[test]
    fn comment_opener_in_fence_or_inline_code_is_protected() {
        let text = "```\n<!-- not closed\n```\n\nUse `<!-- ` here 5.\n\nNext 6.\n";
        assert_eq!(parse_warnings(text), []);
        assert_eq!(
            parse(text)[0].blocks,
            [
                Block::Fence("```\n<!-- not closed\n```".into()),
                paragraph("Use `<!-- ` here 5."),
                paragraph("Next 6."),
            ]
        );
    }

    #[test]
    fn caption_starting_like_markup_stays_paragraph_text() {
        for caption in [
            "# Not a heading",
            "| a | b |",
            "$$",
            "```",
            "![](b.png) # twice",
        ] {
            let text = format!("![](a.png) {caption}\nnext line 5\n");
            let sections = parse(&text);
            assert_eq!(sections.len(), 1, "{caption}");
            assert_eq!(sections[0].name, "");
            assert_eq!(
                sections[0].blocks,
                [paragraph(&format!("{caption}\nnext line 5"))],
                "{caption}"
            );
            assert_eq!(parse_warnings(&text), [], "{caption}");
        }
    }

    #[test]
    fn closed_fence_holding_a_heading_line_warns_at_its_opening() {
        let text = "Text 1.\n\n```\n# comment 2\ncode\n```\n";
        assert_eq!(parse_warnings(text), [(3, WarningKind::FenceSpansHeading)]);
        assert_eq!(
            parse(text)[0].blocks,
            [
                paragraph("Text 1."),
                Block::Fence("```\n# comment 2\ncode\n```".into())
            ]
        );
    }

    #[test]
    fn stray_fence_pairing_with_a_real_one_is_reported_where_it_is() {
        let text = "```\ntext 1\n\n# Head\n\n```\ncode 2\n```\n";
        assert_eq!(parse_warnings(text)[0], (1, WarningKind::FenceSpansHeading));
    }

    #[test]
    fn fence_without_heading_line_does_not_warn() {
        assert_eq!(parse_warnings("```\ncode #1\n#nospace\n```\n"), []);
    }

    #[test]
    fn comment_across_table_rows_is_removed_whole() {
        let text = "| a <!--x | b |\n| c | d --> |\n";
        assert_eq!(parse_warnings(text), []);
        assert_eq!(parse(text)[0].blocks, [Block::Table(vec!["| a  |".into()])]);
    }

    #[test]
    fn nested_comments_are_removed_whole() {
        let sections = parse("a <!-- x <!-- y --> z --> b\n");
        assert_eq!(sections[0].blocks, [paragraph("a  b")]);
        assert_eq!(parse_warnings("a <!-- x <!-- y --> z --> b\n"), []);
    }

    #[test]
    fn comment_over_blank_line_and_heading_is_removed_whole() {
        let text = "Before <!--\n\n## Hidden heading\n\nmore\n-->after.\n\n## Real\n\nBody 3.\n";
        let sections = parse(text);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].blocks, [paragraph("Before after.")]);
        assert_eq!(sections[1].name, "Real");
        assert_eq!(
            parse_warnings(text),
            [(1, WarningKind::CommentSpansHeading)]
        );
    }

    #[test]
    fn unclosed_outer_comment_keeps_text_but_loses_inner_pair() {
        let text = "Text 1.\n\nOuter <!-- open\nmid <!-- inner --> tail 4\n\nNext 5.\n";
        assert_eq!(parse_warnings(text), [(3, WarningKind::UnclosedComment)]);
        assert_eq!(
            parse(text)[0].blocks,
            [
                paragraph("Text 1."),
                paragraph("Outer <!-- open\nmid  tail 4"),
                paragraph("Next 5."),
            ]
        );
    }

    #[test]
    fn stray_comment_close_is_kept_without_warning() {
        let text = "Value a --> b 6.\n";
        assert_eq!(parse_warnings(text), []);
        assert_eq!(parse(text)[0].blocks, [paragraph("Value a --> b 6.")]);
    }

    #[test]
    fn warnings_after_a_removed_multi_line_comment_keep_file_lines() {
        let text = "<!-- a\nb -->\nText <!-- open\n";
        assert_eq!(parse_warnings(text), [(3, WarningKind::UnclosedComment)]);
    }

    #[test]
    fn comment_markers_in_fences_are_ignored() {
        let text = "```\n<!-- x\n-->\n```\n\nText <!-- open 7\n";
        assert_eq!(parse_warnings(text), [(6, WarningKind::UnclosedComment)]);
        assert_eq!(
            parse(text)[0].blocks[0],
            Block::Fence("```\n<!-- x\n-->\n```".into())
        );
    }

    #[test]
    fn line_that_is_only_a_comment_does_not_split_the_paragraph() {
        let sections = parse("One 1.\n<!-- note -->\nTwo 2.\n");
        assert_eq!(sections[0].blocks, [paragraph("One 1.\nTwo 2.")]);
    }

    #[test]
    fn comment_markers_in_formulas_are_ignored() {
        let text = "Text.\n\n$$\na <!-- b\n$$\n\nAfter -->x\n";
        assert_eq!(parse_warnings(text), []);
        assert_eq!(
            parse(text)[0].blocks,
            [
                paragraph("Text."),
                Block::Formula("$$\na <!-- b\n$$".into()),
                paragraph("After -->x"),
            ]
        );
    }

    #[test]
    fn comment_removing_no_heading_does_not_warn() {
        assert_eq!(parse_warnings("A <!-- x\n\ny --> b\n"), []);
    }

    #[test]
    fn heading_on_the_first_comment_line_is_not_removed_so_no_warning() {
        let text = "## Title <!-- c\nmore\n-->\n";
        assert_eq!(parse_warnings(text), []);
        assert_eq!(parse(text)[0].name, "Title");
    }
}
