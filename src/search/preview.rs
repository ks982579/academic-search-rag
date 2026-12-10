//! The one-line preview of a passage, shared by text output and `--json`.

/// Characters kept before the dots.
pub const PREVIEW_CHARS: usize = 300;

/// Whitespace collapsed to single spaces, then cut at a word end when over the limit.
pub fn preview(text: &str) -> String {
    let collapsed: Vec<char> = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect();
    if collapsed.len() <= PREVIEW_CHARS {
        return collapsed.into_iter().collect();
    }
    let kept: &[char] = &collapsed[..cut_length(&collapsed)];
    format!("{}...", kept.iter().collect::<String>())
}

/// A space right after the limit means the first 300 characters end on a word end.
/// A first word longer than the limit has no space to cut at, so it is cut at the limit.
fn cut_length(collapsed: &[char]) -> usize {
    if collapsed[PREVIEW_CHARS] == ' ' {
        return PREVIEW_CHARS;
    }
    collapsed[..PREVIEW_CHARS]
        .iter()
        .rposition(|&character| character == ' ')
        .unwrap_or(PREVIEW_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_short_text_unchanged() {
        assert_eq!(preview("A short passage."), "A short passage.");
        let exact: String = "a".repeat(PREVIEW_CHARS);
        assert_eq!(preview(&exact), exact);
    }

    #[test]
    fn whitespace_runs_collapse_to_one_space_and_ends_are_trimmed() {
        assert_eq!(preview("  one\n\ntwo \t three\n"), "one two three");
    }

    #[test]
    fn preview_cuts_at_word_end_with_dots() {
        let text: String = "word ".repeat(100);
        let cut: String = preview(&text);
        assert!(cut.ends_with("word..."), "{cut}");
        assert_eq!(cut.chars().count(), 299 + 3);
        assert!(cut.chars().count() <= PREVIEW_CHARS + 3);
    }

    #[test]
    fn cut_never_lands_inside_a_word() {
        let text: String = format!("{} {}", "a".repeat(297), "bbbbbbbbbb tail");
        assert_eq!(preview(&text), format!("{}...", "a".repeat(297)));
    }

    #[test]
    fn word_ending_exactly_at_the_limit_is_kept() {
        let text: String = format!("{} next words", "a".repeat(PREVIEW_CHARS));
        assert_eq!(preview(&text), format!("{}...", "a".repeat(PREVIEW_CHARS)));
    }

    #[test]
    fn trailing_punctuation_is_kept() {
        let text: String = format!("{}, {}", "a".repeat(250), "b".repeat(100));
        assert_eq!(preview(&text), format!("{},...", "a".repeat(250)));
    }

    #[test]
    fn preview_single_long_word_cut_at_300() {
        let text: String = "x".repeat(500);
        assert_eq!(preview(&text), format!("{}...", "x".repeat(PREVIEW_CHARS)));
    }

    #[test]
    fn count_is_in_characters_not_bytes() {
        let text: String = "\u{e9}".repeat(PREVIEW_CHARS);
        assert_eq!(preview(&text), text);
        let longer: String = "\u{e9}".repeat(PREVIEW_CHARS + 1);
        assert_eq!(
            preview(&longer),
            format!("{}...", "\u{e9}".repeat(PREVIEW_CHARS))
        );
    }
}
