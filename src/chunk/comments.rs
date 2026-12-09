//! One pass that removes HTML comments across lines, nesting included.
//!
//! `<!--` pushes, `-->` pops (see `styling_html::match_comment_markers`). A comment
//! goes whole from its first `<!--` to the `-->` that empties the stack, over blank
//! lines and headings. A `<!--` that never closes is kept and warned about.

use super::blocks::{FORMULA_DELIMITER, Line, fence_end, formula_end, is_heading};
use super::{MarkdownWarning, WarningKind};
use crate::styling_html::{
    COMMENT_CLOSE, CommentMarker, comment_markers_in, match_comment_markers,
};

const FENCE_MARKER: &str = "```";
const LINE_SEPARATOR: &str = "\n";

/// A marker with its byte offset in the lines joined by `\n`.
type LocatedMarker = (usize, CommentMarker);

pub(super) fn remove_comments(lines: Vec<Line>) -> (Vec<Line>, Vec<MarkdownWarning>) {
    let starts: Vec<usize> = line_starts(&lines);
    let located: Vec<LocatedMarker> = markers_outside_fences(&lines, &starts);
    let kinds: Vec<CommentMarker> = located.iter().map(|(_, kind)| *kind).collect();
    let matches = match_comment_markers(&kinds);
    let line_number_at = |marker: usize| lines[line_index_at(&starts, located[marker].0)].number;
    let mut warnings: Vec<MarkdownWarning> = matches
        .unclosed
        .iter()
        .map(|&open| MarkdownWarning {
            line: line_number_at(open),
            kind: WarningKind::UnclosedComment,
        })
        .collect();
    warnings.extend(
        matches
            .removed
            .iter()
            .filter(|&&(open, close)| {
                cut_holds_heading(&lines, &starts, located[open].0, located[close].0)
            })
            .map(|&(open, _)| MarkdownWarning {
                line: line_number_at(open),
                kind: WarningKind::CommentSpansHeading,
            }),
    );
    if matches.removed.is_empty() {
        return (lines, warnings);
    }
    let ranges: Vec<(usize, usize)> = matches
        .removed
        .iter()
        .map(|&(open, close)| (located[open].0, located[close].0 + COMMENT_CLOSE.len()))
        .collect();
    (rebuild_lines(&lines, &starts, &ranges), warnings)
}

fn line_starts(lines: &[Line]) -> Vec<usize> {
    let mut starts: Vec<usize> = Vec::with_capacity(lines.len());
    let mut offset: usize = 0;
    for line in lines {
        starts.push(offset);
        offset += line.text.len() + LINE_SEPARATOR.len();
    }
    starts
}

fn line_index_at(starts: &[usize], offset: usize) -> usize {
    starts.partition_point(|&start| start <= offset) - 1
}

/// A heading line after the first line of the cut is lost with it. A stray `<!--`
/// eating real sections should be seen.
fn cut_holds_heading(lines: &[Line], starts: &[usize], open_at: usize, close_at: usize) -> bool {
    let first: usize = line_index_at(starts, open_at);
    let last: usize = line_index_at(starts, close_at);
    lines[first + 1..=last].iter().any(is_heading)
}

/// Fence and `$$` lines are skipped whole: code and maths may show `<!--` as an example.
fn markers_outside_fences(lines: &[Line], starts: &[usize]) -> Vec<LocatedMarker> {
    let mut located: Vec<LocatedMarker> = Vec::new();
    let mut index: usize = 0;
    while index < lines.len() {
        if lines[index].text.trim().starts_with(FENCE_MARKER) {
            index = fence_end(lines, index).0;
            continue;
        }
        if lines[index].text.trim() == FORMULA_DELIMITER {
            index = formula_end(lines, index).0;
            continue;
        }
        located.extend(
            comment_markers_in(&lines[index].text)
                .into_iter()
                .map(|(offset, kind)| (starts[index] + offset, kind)),
        );
        index += 1;
    }
    located
}

/// Lines with the ranges cut out. Each output line keeps the number of the file line
/// it starts on, so later warnings stay right. A line left blank by a cut is dropped:
/// a comment alone on a line must not split its paragraph.
fn rebuild_lines(lines: &[Line], starts: &[usize], ranges: &[(usize, usize)]) -> Vec<Line> {
    let joined: String = lines
        .iter()
        .map(|line| line.text.as_str())
        .collect::<Vec<&str>>()
        .join(LINE_SEPARATOR);
    let mut rebuilt: Vec<Line> = Vec::new();
    let mut origin: usize = 0;
    let mut segment_start: usize = 0;
    let mut current = String::new();
    let mut touched_by_cut = false;
    let mut flush = |text: String, origin: usize, touched: bool| {
        if !(touched && text.trim().is_empty()) {
            rebuilt.push(Line {
                number: lines[origin].number,
                text,
                is_caption: lines[origin].is_caption,
            });
        }
    };
    let mut boundaries: Vec<(usize, usize)> = Vec::new();
    for &(start, end) in ranges {
        boundaries.push((segment_start, start));
        segment_start = end;
    }
    boundaries.push((segment_start, joined.len()));
    for (index, &(from, to)) in boundaries.iter().enumerate() {
        touched_by_cut |= index > 0;
        for (offset, character) in joined[from..to].char_indices() {
            if character == '\n' {
                flush(std::mem::take(&mut current), origin, touched_by_cut);
                touched_by_cut = false;
                origin = line_index_at(starts, from + offset + 1);
            } else {
                current.push(character);
            }
        }
    }
    flush(current, origin, touched_by_cut);
    rebuilt
}
