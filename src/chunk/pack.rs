//! Packs one section's blocks into passage texts.
//!
//! Blocks become units (a unit is never cut, except an over-long paragraph, table or
//! fence, which is split first). Units are joined greedily up to `TARGET_CHARS`.

use super::sentences::split_sentences;
use super::{Block, Section, TARGET_CHARS};

const UNIT_SEPARATOR: &str = "\n\n";
/// Sentence pieces carry their own trailing whitespace, so none is added.
const SENTENCE_SEPARATOR: &str = "";
const LINE_SEPARATOR: &str = "\n";
/// Longest paragraph worth repeating at the start of the next passage.
const OVERLAP_MAX_CHARS: usize = TARGET_CHARS / 2;
const SEPARATOR_ROW_CHARS: &str = "|-: \t";
/// A table header is the first row plus the `|---|` row.
const TABLE_HEADER_ROWS: usize = 2;

/// What packing may do with a piece of a section.
struct Unit {
    text: String,
    /// A `$$` block that follows attaches here; false for tables and fences.
    accepts_formula: bool,
    /// Whole prose paragraph: may open the next passage.
    overlap_candidate: bool,
}

/// Passage texts of one section, in order. A section with no blocks gives none.
pub fn pack_section(section: &Section) -> Vec<String> {
    pack_units(section_units(&section.blocks))
}

fn section_units(blocks: &[Block]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(text) => units.extend(paragraph_units(text)),
            Block::Formula(text) => attach_formula(&mut units, text),
            Block::Table(rows) => units.extend(table_units(rows)),
            Block::Fence(text) => units.extend(fence_units(text)),
        }
    }
    units
}

/// A formula joins the unit before it so the passage keeps the sentence that
/// introduces it. With nothing to join, it stands alone but later formulas join it.
fn attach_formula(units: &mut Vec<Unit>, formula: &str) {
    match units.last_mut() {
        Some(previous) if previous.accepts_formula => {
            previous.text.push_str(UNIT_SEPARATOR);
            previous.text.push_str(formula);
            previous.overlap_candidate = false;
        }
        _ => units.push(Unit {
            text: formula.to_string(),
            accepts_formula: true,
            overlap_candidate: false,
        }),
    }
}

fn paragraph_units(text: &str) -> Vec<Unit> {
    if char_count(text) <= TARGET_CHARS {
        return vec![Unit {
            text: text.to_string(),
            accepts_formula: true,
            overlap_candidate: char_count(text) <= OVERLAP_MAX_CHARS,
        }];
    }
    let sentences: Vec<String> = split_sentences(text);
    greedy_join(&sentences, SENTENCE_SEPARATOR, 0)
        .into_iter()
        .map(|piece| Unit {
            text: piece,
            accepts_formula: true,
            overlap_candidate: false,
        })
        .collect()
}

/// Over-long tables split between rows; a piece repeats the header and `|---|` row.
fn table_units(rows: &[String]) -> Vec<Unit> {
    let whole: String = rows.join(LINE_SEPARATOR);
    let has_header: bool = rows.len() >= TABLE_HEADER_ROWS && is_separator_row(&rows[1]);
    let header_rows: usize = if has_header { TABLE_HEADER_ROWS } else { 0 };
    let pieces: Vec<String> = if char_count(&whole) <= TARGET_CHARS || rows.len() <= header_rows {
        vec![whole]
    } else {
        let header: String = rows[..header_rows].join(LINE_SEPARATOR);
        let reserved: usize = if has_header {
            char_count(&header) + char_count(LINE_SEPARATOR)
        } else {
            0
        };
        greedy_join(&rows[header_rows..], LINE_SEPARATOR, reserved)
            .into_iter()
            .map(|piece| match has_header {
                true => format!("{header}{LINE_SEPARATOR}{piece}"),
                false => piece,
            })
            .collect()
    };
    pieces.into_iter().map(atomic_unit).collect()
}

fn is_separator_row(row: &str) -> bool {
    row.contains('-') && row.chars().all(|c| SEPARATOR_ROW_CHARS.contains(c))
}

/// Over-long fences split between lines.
fn fence_units(text: &str) -> Vec<Unit> {
    if char_count(text) <= TARGET_CHARS {
        return vec![atomic_unit(text.to_string())];
    }
    let lines: Vec<String> = text.split(LINE_SEPARATOR).map(str::to_string).collect();
    greedy_join(&lines, LINE_SEPARATOR, 0)
        .into_iter()
        .map(atomic_unit)
        .collect()
}

fn atomic_unit(text: String) -> Unit {
    Unit {
        text,
        accepts_formula: false,
        overlap_candidate: false,
    }
}

/// Joins items into pieces of at most `TARGET_CHARS - reserved_chars` chars. An
/// item over the limit gets its own piece rather than being cut.
fn greedy_join(items: &[String], separator: &str, reserved_chars: usize) -> Vec<String> {
    let limit: usize = TARGET_CHARS.saturating_sub(reserved_chars);
    let mut pieces: Vec<String> = Vec::new();
    let mut current: String = String::new();
    for item in items {
        let joined_len: usize =
            char_count(&current) + char_count(separator) + char_count(item.trim_end());
        if !current.is_empty() && joined_len > limit {
            pieces.push(take_trimmed(&mut current));
        }
        if !current.is_empty() {
            current.push_str(separator);
        }
        current.push_str(item);
    }
    if !current.is_empty() {
        pieces.push(take_trimmed(&mut current));
    }
    pieces
}

fn take_trimmed(text: &mut String) -> String {
    std::mem::take(text).trim_end().to_string()
}

/// Joins units into passages. A new passage opens with the last unit of the one
/// before when that is an overlap candidate and the new unit still fits with it.
fn pack_units(units: Vec<Unit>) -> Vec<String> {
    let mut passages: Vec<String> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    let mut parts_len: usize = 0;
    let mut overlap: Option<String> = None;
    for unit in units {
        let unit_len: usize = char_count(&unit.text);
        let added_len: usize = char_count(UNIT_SEPARATOR) + unit_len;
        if !parts.is_empty() && parts_len + added_len > TARGET_CHARS {
            passages.push(parts.join(UNIT_SEPARATOR));
            parts.clear();
            parts_len = 0;
            let fits_after_overlap = |text: &String| char_count(text) + added_len <= TARGET_CHARS;
            if let Some(repeated) = overlap.take().filter(fits_after_overlap) {
                parts_len = char_count(&repeated);
                parts.push(repeated);
            }
        }
        parts_len += if parts.is_empty() {
            unit_len
        } else {
            added_len
        };
        overlap = unit.overlap_candidate.then(|| unit.text.clone());
        parts.push(unit.text);
    }
    if !parts.is_empty() {
        passages.push(parts.join(UNIT_SEPARATOR));
    }
    passages
}

fn char_count(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::{Block, TARGET_CHARS};

    fn section_of(blocks: Vec<Block>) -> Section {
        Section {
            name: "S".into(),
            level: 1,
            blocks,
        }
    }

    fn prose(letter: char, length: usize) -> Block {
        Block::Paragraph(letter.to_string().repeat(length))
    }

    fn run(letter: char, length: usize) -> String {
        letter.to_string().repeat(length)
    }

    fn chars(text: &str) -> usize {
        text.chars().count()
    }

    fn formula(body: &str) -> Block {
        Block::Formula(format!("$$\n{body}\n$$"))
    }

    #[test]
    fn blocks_pack_up_to_target() {
        let passages = pack_section(&section_of(vec![
            prose('a', 700),
            prose('b', 700),
            prose('c', 700),
        ]));
        assert_eq!(passages.len(), 2);
        assert_eq!(
            passages[0],
            format!("{}\n\n{}", run('a', 700), run('b', 700))
        );
        assert!(passages[1].ends_with(&run('c', 700)));
    }

    #[test]
    fn size_counts_chars_not_bytes() {
        let wide = "é".repeat(700);
        let passages = pack_section(&section_of(vec![
            Block::Paragraph(wide.clone()),
            Block::Paragraph(wide.clone()),
        ]));
        assert_eq!(passages.len(), 1);
        assert_eq!(chars(&passages[0]), 1_402);
    }

    #[test]
    fn next_passage_repeats_last_short_paragraph() {
        let passages = pack_section(&section_of(vec![
            prose('a', 700),
            prose('b', 700),
            prose('c', 700),
        ]));
        assert_eq!(
            passages[1],
            format!("{}\n\n{}", run('b', 700), run('c', 700))
        );
    }

    #[test]
    fn long_paragraph_not_repeated() {
        let passages = pack_section(&section_of(vec![
            prose('a', 100),
            prose('b', 800),
            prose('c', 700),
        ]));
        assert_eq!(passages.len(), 2);
        assert_eq!(passages[1], run('c', 700));
    }

    #[test]
    fn overlap_skipped_when_it_would_overfill() {
        let passages = pack_section(&section_of(vec![
            prose('a', 700),
            prose('b', 700),
            prose('c', 1_300),
        ]));
        assert_eq!(passages[1], run('c', 1_300));
    }

    #[test]
    fn table_is_not_repeated_as_overlap() {
        let row = format!("| {} |", run('t', 100));
        let passages = pack_section(&section_of(vec![
            prose('a', 1_000),
            Block::Table(vec![row.clone()]),
            prose('c', 1_200),
        ]));
        assert_eq!(passages.len(), 2);
        assert_eq!(passages[1], run('c', 1_200));
    }

    #[test]
    fn paragraph_with_formula_is_not_repeated_as_overlap() {
        let passages = pack_section(&section_of(vec![
            prose('a', 1_000),
            prose('b', 200),
            formula("f"),
            prose('c', 1_000),
        ]));
        assert_eq!(passages[1], run('c', 1_000));
    }

    #[test]
    fn formula_stays_with_paragraph_before() {
        let passages = pack_section(&section_of(vec![
            prose('a', 1_400),
            formula(&run('f', 294)),
        ]));
        assert_eq!(passages.len(), 1);
        assert_eq!(chars(&passages[0]), 1_400 + 2 + 300);
    }

    #[test]
    fn consecutive_formulas_all_attach() {
        let passages = pack_section(&section_of(vec![
            prose('a', 1_400),
            formula("f1"),
            formula("f2"),
            prose('b', 600),
        ]));
        assert_eq!(passages.len(), 2);
        assert!(passages[0].ends_with("$$\nf1\n$$\n\n$$\nf2\n$$"));
        assert_eq!(passages[1], run('b', 600));
    }

    #[test]
    fn formula_first_in_section_alone() {
        let passages = pack_section(&section_of(vec![formula("f"), prose('b', 1_495)]));
        assert_eq!(passages, ["$$\nf\n$$".to_string(), run('b', 1_495)]);
    }

    #[test]
    fn formula_after_table_stands_alone() {
        let table = Block::Table(vec![format!("| {} |", run('t', 700))]);
        let passages = pack_section(&section_of(vec![table, formula(&run('f', 900))]));
        assert_eq!(passages.len(), 2);
    }

    #[test]
    fn formula_attaches_to_last_piece_of_split_paragraph() {
        let sentence = |letter: char| format!("{}.", run(letter, 799));
        let paragraph = format!(
            "{} {} {} {}",
            sentence('A'),
            sentence('B'),
            sentence('C'),
            sentence('D')
        );
        let passages = pack_section(&section_of(vec![Block::Paragraph(paragraph), formula("f")]));
        let last = passages.last().unwrap();
        assert!(last.ends_with("$$\nf\n$$"));
        assert!(last.contains(&sentence('D')));
        assert!(!passages[0].contains("$$"));
    }

    #[test]
    fn long_paragraph_splits_at_sentence_end() {
        let sentence = |letter: char| format!("{}.", run(letter, 498));
        let paragraph = format!(
            "{} {} {} {}",
            sentence('A'),
            sentence('B'),
            sentence('C'),
            sentence('D')
        );
        let passages = pack_section(&section_of(vec![Block::Paragraph(paragraph)]));
        assert_eq!(passages.len(), 2);
        assert_eq!(
            passages[0],
            format!("{} {} {}", sentence('A'), sentence('B'), sentence('C'))
        );
        assert_eq!(passages[1], sentence('D'));
    }

    #[test]
    fn sentence_over_target_stays_whole() {
        let passages = pack_section(&section_of(vec![prose('a', 2_000)]));
        assert_eq!(passages, [run('a', 2_000)]);
    }

    fn table_with_rows(row_count: usize, row_width: usize) -> Vec<String> {
        let mut lines = vec!["| H1 | H2 |".to_string(), "|---|---|".to_string()];
        for row in 0..row_count {
            lines.push(format!("| r{row} | {} |", run('x', row_width)));
        }
        lines
    }

    #[test]
    fn long_table_repeats_header() {
        let passages = pack_section(&section_of(vec![Block::Table(table_with_rows(6, 500))]));
        assert!(passages.len() >= 2);
        for passage in &passages {
            assert!(
                passage.starts_with("| H1 | H2 |\n|---|---|\n| r"),
                "{passage}"
            );
            assert!(chars(passage) <= TARGET_CHARS);
        }
        let all: String = passages.join("\n");
        for row in 0..6 {
            assert_eq!(all.matches(&format!("| r{row} |")).count(), 1);
        }
    }

    #[test]
    fn short_table_is_one_unit() {
        let passages = pack_section(&section_of(vec![Block::Table(table_with_rows(2, 10))]));
        assert_eq!(passages.len(), 1);
        assert_eq!(passages[0].lines().count(), 4);
    }

    #[test]
    fn table_without_separator_no_header() {
        let lines: Vec<String> = (0..6)
            .map(|row| format!("| r{row} | {} |", run('x', 500)))
            .collect();
        let passages = pack_section(&section_of(vec![Block::Table(lines)]));
        assert!(passages.len() >= 2);
        assert!(passages[1].starts_with("| r"));
        assert!(!passages[1].starts_with("| r0 |"));
        let all: String = passages.join("\n");
        assert_eq!(all.matches("| r0 |").count(), 1);
    }

    #[test]
    fn oversize_row_stays_whole() {
        let lines = vec![
            "| H |".to_string(),
            "|---|".to_string(),
            format!("| small {} |", run('s', 10)),
            format!("| big {} |", run('B', 2_000)),
        ];
        let passages = pack_section(&section_of(vec![Block::Table(lines)]));
        assert!(passages.iter().any(|p| p.contains(&run('B', 2_000))));
        let big = passages.iter().find(|p| p.contains("| big")).unwrap();
        assert!(big.starts_with("| H |\n|---|\n| big"));
    }

    #[test]
    fn long_fence_splits_between_lines() {
        let mut lines = vec!["```".to_string()];
        lines.extend((0..10).map(|n| format!("L{n} {}", run('z', 400))));
        lines.push("```".to_string());
        let passages = pack_section(&section_of(vec![Block::Fence(lines.join("\n"))]));
        assert!(passages.len() >= 3);
        assert!(passages.iter().all(|p| chars(p) <= TARGET_CHARS));
        assert_eq!(passages.join("\n"), lines.join("\n"));
    }

    #[test]
    fn short_fence_is_one_unit_with_neighbours() {
        let passages = pack_section(&section_of(vec![
            prose('a', 100),
            Block::Fence("```\ncode\n```".into()),
        ]));
        assert_eq!(passages, [format!("{}\n\n```\ncode\n```", run('a', 100))]);
    }

    #[test]
    fn list_stays_in_one_passage() {
        let list = "- item 51\n- item 52\n- item 53".to_string();
        let passages = pack_section(&section_of(vec![Block::Paragraph(list.clone())]));
        assert_eq!(passages, [list]);
    }

    #[test]
    fn empty_section_gives_no_passage() {
        assert!(pack_section(&section_of(vec![])).is_empty());
    }

    #[test]
    fn split_paragraph_keeps_original_whitespace() {
        let sentence = |letter: char| format!("{}.", run(letter, 498));
        let paragraph = format!(
            "{}\n{}  {} {}",
            sentence('A'),
            sentence('B'),
            sentence('C'),
            sentence('D')
        );
        let passages = pack_section(&section_of(vec![Block::Paragraph(paragraph)]));
        assert_eq!(passages.len(), 2);
        assert_eq!(
            passages[0],
            format!("{}\n{}  {}", sentence('A'), sentence('B'), sentence('C'))
        );
        assert_eq!(passages[1], sentence('D'));
    }
}
