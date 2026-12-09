//! Sentence ends for splitting an over-long paragraph.
//!
//! Hand-written: a segmentation crate splits after `Dr. ` and needs the same `$`
//! masking. Under-splitting is safe; the packer only needs some boundaries.

const SENTENCE_END_MARKS: [char; 3] = ['.', '?', '!'];
const MATH_DELIMITER: char = '$';
/// Chars a sentence may start with besides an uppercase letter or digit.
const SENTENCE_START_PUNCTUATION: [char; 2] = ['(', '$'];
/// Chars that may wrap an abbreviation, as in `(e.g.`.
const ABBREVIATION_WRAPPERS: [char; 4] = ['(', '[', '"', '\''];
const ABBREVIATIONS: [&str; 20] = [
    "fig.", "figs.", "eq.", "eqs.", "dr.", "al.", "e.g.", "i.e.", "vs.", "no.", "sec.", "p.",
    "pp.", "mr.", "mrs.", "ms.", "prof.", "cf.", "ref.", "refs.",
];

/// Sentences in order, trimmed. Joining them with a space restores the paragraph
/// up to whitespace.
pub fn split_sentences(paragraph: &str) -> Vec<String> {
    let chars: Vec<(usize, char)> = paragraph.char_indices().collect();
    let in_math: Vec<bool> = math_mask(&chars);
    let mut sentences: Vec<String> = Vec::new();
    let mut sentence_start: usize = 0;
    for (index, (byte, mark)) in chars.iter().enumerate() {
        if ends_sentence(paragraph, &chars, &in_math, index) {
            let sentence_end: usize = byte + mark.len_utf8();
            sentences.push(paragraph[sentence_start..sentence_end].trim().to_string());
            sentence_start = sentence_end;
        }
    }
    let tail: &str = paragraph[sentence_start..].trim();
    if !tail.is_empty() {
        sentences.push(tail.to_string());
    }
    sentences
}

/// Marks chars inside a balanced `$...$` pair. A `$` with no closing `$` is text:
/// prose about prices or code must not hide the rest of the paragraph.
fn math_mask(chars: &[(usize, char)]) -> Vec<bool> {
    let mut mask: Vec<bool> = vec![false; chars.len()];
    let mut index: usize = 0;
    while index < chars.len() {
        let closing: Option<usize> = (chars[index].1 == MATH_DELIMITER)
            .then(|| {
                chars[index + 1..]
                    .iter()
                    .position(|(_, c)| *c == MATH_DELIMITER)
            })
            .flatten()
            .map(|offset| index + 1 + offset);
        match closing {
            Some(close) => {
                mask[index..=close].fill(true);
                index = close + 1;
            }
            None => index += 1,
        }
    }
    mask
}

fn ends_sentence(paragraph: &str, chars: &[(usize, char)], in_math: &[bool], index: usize) -> bool {
    let (byte, mark) = chars[index];
    if !SENTENCE_END_MARKS.contains(&mark) || in_math[index] {
        return false;
    }
    let followed_by_whitespace: bool = chars.get(index + 1).is_some_and(|(_, c)| c.is_whitespace());
    let next_starts_sentence: bool = chars[index + 1..]
        .iter()
        .find(|(_, c)| !c.is_whitespace())
        .is_some_and(|(_, c)| starts_sentence(*c));
    let is_abbreviation: bool = mark == '.' && ends_with_abbreviation(&paragraph[..byte + 1]);
    followed_by_whitespace && next_starts_sentence && !is_abbreviation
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_at_period_question_and_exclamation() {
        let pieces = split_sentences("First one 11. Second one 22? Third 33! Fourth 44.");
        assert_eq!(
            pieces,
            ["First one 11.", "Second one 22?", "Third 33!", "Fourth 44."]
        );
    }

    #[test]
    fn splits_before_digit_paren_and_dollar() {
        let pieces = split_sentences("Alpha 1. 2nd step 2. (b) third 3. $x$ holds 4.");
        assert_eq!(
            pieces,
            ["Alpha 1.", "2nd step 2.", "(b) third 3.", "$x$ holds 4."]
        );
    }

    #[test]
    fn lowercase_after_period_is_not_a_boundary() {
        assert_eq!(split_sentences("see a. then b."), ["see a. then b."]);
    }

    #[test]
    fn no_split_after_abbreviation() {
        let text = "See Fig. 3 and Dr. Smith, Eq. 4, Sec. 5, Smith et al. (2020), e.g. Foo, i.e. Bar vs. Baz, p. 7, pp. 8.";
        assert_eq!(split_sentences(text), [text]);
    }

    #[test]
    fn no_split_inside_inline_math() {
        let pieces = split_sentences("Let $x. Y$ be 5. Next 6.");
        assert_eq!(pieces, ["Let $x. Y$ be 5.", "Next 6."]);
    }

    #[test]
    fn unbalanced_dollar_is_plain_text() {
        let pieces = split_sentences("It costs $5 total. Then 6.");
        assert_eq!(pieces, ["It costs $5 total.", "Then 6."]);
    }

    #[test]
    fn decimal_point_is_not_a_boundary() {
        assert_eq!(split_sentences("Value 1.5 Big 2."), ["Value 1.5 Big 2."]);
    }

    #[test]
    fn newline_counts_as_whitespace() {
        assert_eq!(split_sentences("One 1.\nTwo 2."), ["One 1.", "Two 2."]);
    }

    #[test]
    fn text_without_boundary_is_one_piece() {
        assert_eq!(split_sentences("no end here"), ["no end here"]);
    }
}
