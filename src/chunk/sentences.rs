//! Sentence ends for splitting an over-long paragraph.
//!
//! Hand-written: a segmentation crate splits after `Dr. ` and needs the same `$`
//! masking. Under-splitting is safe; the packer only needs some boundaries.

use crate::spans::math_mask;

const SENTENCE_END_MARKS: [char; 3] = ['.', '?', '!'];
/// Chars a sentence may start with besides an uppercase letter or digit.
const SENTENCE_START_PUNCTUATION: [char; 2] = ['(', '$'];
/// Chars that may wrap an abbreviation, as in `(e.g.`.
const ABBREVIATION_WRAPPERS: [char; 4] = ['(', '[', '"', '\''];
const ABBREVIATIONS: [&str; 20] = [
    "fig.", "figs.", "eq.", "eqs.", "dr.", "al.", "e.g.", "i.e.", "vs.", "no.", "sec.", "p.",
    "pp.", "mr.", "mrs.", "ms.", "prof.", "cf.", "ref.", "refs.",
];

/// Sentences in order, each with the whitespace that follows it, so the pieces
/// concatenate back to the paragraph exactly.
pub fn split_sentences(paragraph: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = paragraph.char_indices().collect();
    let in_math: Vec<bool> = math_mask(&chars);
    let mut sentences: Vec<String> = Vec::new();
    let mut sentence_start: usize = 0;
    for index in 0..chars.len() {
        if let Some(next_start) = next_sentence_start(paragraph, &chars, &in_math, index) {
            sentences.push(paragraph[sentence_start..next_start].to_string());
            sentence_start = next_start;
        }
    }
    if sentence_start < paragraph.len() {
        sentences.push(paragraph[sentence_start..].to_string());
    }
    sentences
}

/// Byte offset where the next sentence starts, when the char at `index` ends one.
fn next_sentence_start(
    paragraph: &str,
    chars: &[(usize, char)],
    in_math: &[bool],
    index: usize,
) -> Option<usize> {
    let (byte, mark) = chars[index];
    if !SENTENCE_END_MARKS.contains(&mark) || in_math[index] {
        return None;
    }
    let followed_by_whitespace: bool = chars.get(index + 1).is_some_and(|(_, c)| c.is_whitespace());
    let (next_byte, next_char) = *chars[index + 1..]
        .iter()
        .find(|(_, c)| !c.is_whitespace())?;
    let text_up_to_mark: &str = &paragraph[..byte + 1];
    let is_non_boundary_period: bool = mark == '.'
        && (ends_with_abbreviation(text_up_to_mark) || ends_with_list_marker(text_up_to_mark));
    (followed_by_whitespace && starts_sentence(next_char) && !is_non_boundary_period)
        .then_some(next_byte)
}

fn starts_sentence(first: char) -> bool {
    first.is_uppercase() || first.is_ascii_digit() || SENTENCE_START_PUNCTUATION.contains(&first)
}

fn ends_with_abbreviation(text_up_to_period: &str) -> bool {
    let last_word: &str = text_up_to_period
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or_default()
        .trim_start_matches(ABBREVIATION_WRAPPERS);
    ABBREVIATIONS.contains(&last_word.to_lowercase().as_str())
}

/// `12.` alone at the start of a line (indented or not) is a numbered-list marker.
/// `In 2020.` mid-line is a year that may end a sentence.
fn ends_with_list_marker(text_up_to_period: &str) -> bool {
    let word_start: usize = text_up_to_period
        .rfind(char::is_whitespace)
        .map_or(0, |space| {
            let space_char: char = text_up_to_period[space..].chars().next().unwrap_or(' ');
            space + space_char.len_utf8()
        });
    let before_word: &str = text_up_to_period[..word_start].trim_end_matches([' ', '\t']);
    let starts_line: bool = before_word.is_empty() || before_word.ends_with('\n');
    let number: &str = text_up_to_period[word_start..].trim_end_matches('.');
    starts_line && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split_trimmed(paragraph: &str) -> Vec<String> {
        split_sentences(paragraph)
            .into_iter()
            .map(|piece| piece.trim_end().to_string())
            .collect()
    }

    #[test]
    fn splits_at_period_question_and_exclamation() {
        let pieces = split_trimmed("First one 11. Second one 22? Third 33! Fourth 44.");
        assert_eq!(
            pieces,
            ["First one 11.", "Second one 22?", "Third 33!", "Fourth 44."]
        );
    }

    #[test]
    fn splits_before_digit_paren_and_dollar() {
        let pieces = split_trimmed("Alpha 1. 2nd step 2. (b) third 3. $x$ holds 4.");
        assert_eq!(
            pieces,
            ["Alpha 1.", "2nd step 2.", "(b) third 3.", "$x$ holds 4."]
        );
    }

    #[test]
    fn lowercase_after_period_is_not_a_boundary() {
        assert_eq!(split_trimmed("see a. then b."), ["see a. then b."]);
    }

    #[test]
    fn no_split_after_abbreviation() {
        let text = "See Fig. 3 and Dr. Smith, Eq. 4, Sec. 5, Smith et al. (2020), e.g. Foo, i.e. Bar vs. Baz, p. 7, pp. 8.";
        assert_eq!(split_trimmed(text), [text]);
    }

    #[test]
    fn no_split_inside_inline_math() {
        let pieces = split_trimmed("Let $x. Y$ be 5. Next 6.");
        assert_eq!(pieces, ["Let $x. Y$ be 5.", "Next 6."]);
    }

    #[test]
    fn unbalanced_dollar_is_plain_text() {
        let pieces = split_trimmed("It costs $5 total. Then 6.");
        assert_eq!(pieces, ["It costs $5 total.", "Then 6."]);
    }

    #[test]
    fn decimal_point_is_not_a_boundary() {
        assert_eq!(split_trimmed("Value 1.5 Big 2."), ["Value 1.5 Big 2."]);
    }

    #[test]
    fn newline_counts_as_whitespace() {
        assert_eq!(split_trimmed("One 1.\nTwo 2."), ["One 1.", "Two 2."]);
    }

    #[test]
    fn text_without_boundary_is_one_piece() {
        assert_eq!(split_trimmed("no end here"), ["no end here"]);
    }

    #[test]
    fn pieces_concatenate_to_the_original() {
        let text = "One 1.  Two 2?\nThree 3!\t Four 4.";
        assert_eq!(split_sentences(text).concat(), text);
        assert_eq!(
            split_trimmed(text),
            ["One 1.", "Two 2?", "Three 3!", "Four 4."]
        );
    }

    #[test]
    fn bare_number_at_line_start_is_a_list_marker() {
        let text = "Intro 1.\n12. Item twelve 2. In 2020. The end 3.";
        assert_eq!(
            split_trimmed(text),
            ["Intro 1.", "12. Item twelve 2.", "In 2020.", "The end 3."]
        );
    }

    #[test]
    fn number_marker_at_text_start_is_not_a_boundary() {
        assert_eq!(
            split_trimmed("3. First item 1. Second 2."),
            ["3. First item 1.", "Second 2."]
        );
    }

    #[test]
    fn indented_list_number_is_not_a_boundary() {
        let text = "Intro 1.\n  48. Item 2. Next 3.\n\t49. Two 4.";
        assert_eq!(
            split_trimmed(text),
            ["Intro 1.", "48. Item 2.", "Next 3.", "49. Two 4."]
        );
    }
}
