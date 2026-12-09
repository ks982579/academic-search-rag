//! Spans of prose that markup rules must leave alone: inline code and balanced `$...$`.
//! Masks are per char of a `char_indices` vector, true inside a protected span.

const MATH_DELIMITER: char = '$';
const CODE_DELIMITER: char = '`';

/// Marks chars inside a balanced `$...$` pair. A `$` with no closing `$` is text:
/// prose about prices or code must not hide the rest of the paragraph.
pub fn math_mask(chars: &[(usize, char)]) -> Vec<bool> {
    let mut mask: Vec<bool> = vec![false; chars.len()];
    let mut index: usize = 0;
    while index < chars.len() {
        match closing_math(chars, index) {
            Some(close) => {
                mask[index..=close].fill(true);
                index = close + 1;
            }
            None => index += 1,
        }
    }
    mask
}

/// Like `math_mask`, plus inline code: a backtick run closes at the next run of the
/// same length. An unmatched run is text.
pub fn code_and_math_mask(chars: &[(usize, char)]) -> Vec<bool> {
    let mut mask: Vec<bool> = vec![false; chars.len()];
    let mut index: usize = 0;
    while index < chars.len() {
        let closing: Option<usize> = match chars[index].1 {
            CODE_DELIMITER => closing_code(chars, index),
            _ => closing_math(chars, index),
        };
        match closing {
            Some(close) => {
                mask[index..=close].fill(true);
                index = close + 1;
            }
            None => index += backtick_run(chars, index).max(1),
        }
    }
    mask
}

/// Index of the `$` that closes the math opened at `open`, if `open` is a `$`.
fn closing_math(chars: &[(usize, char)], open: usize) -> Option<usize> {
    if chars[open].1 != MATH_DELIMITER {
        return None;
    }
    chars[open + 1..]
        .iter()
        .position(|(_, c)| *c == MATH_DELIMITER)
        .map(|offset| open + 1 + offset)
}

/// Index of the last backtick of the run that closes the code opened at `open`.
fn closing_code(chars: &[(usize, char)], open: usize) -> Option<usize> {
    let open_length: usize = backtick_run(chars, open);
    let mut index: usize = open + open_length;
    while index < chars.len() {
        let run: usize = backtick_run(chars, index);
        if run == open_length {
            return Some(index + run - 1);
        }
        index += run.max(1);
    }
    None
}

fn backtick_run(chars: &[(usize, char)], start: usize) -> usize {
    chars[start..]
        .iter()
        .take_while(|(_, c)| *c == CODE_DELIMITER)
        .count()
}
