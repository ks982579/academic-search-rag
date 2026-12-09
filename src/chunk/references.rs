//! Finds References sections and drops them.

use super::Section;

const REFERENCES_NAMES: [&str; 5] = [
    "references",
    "reference",
    "bibliography",
    "referências",
    "works cited",
];
const ROMAN_NUMERAL_CHARS: &str = "IVXLCDM";

/// Drops each References section and everything under it up to the next heading of
/// the same or higher level (fewer or equal `#`); deeper headings inside belong to it.
pub fn drop_references(sections: Vec<Section>) -> Vec<Section> {
    let dropped: Vec<bool> = references_flags(&sections);
    sections
        .into_iter()
        .zip(dropped)
        .filter(|(_, is_dropped)| !is_dropped)
        .map(|(section, _)| section)
        .collect()
}

/// One flag per section: true when `drop_references` removes it.
pub fn references_flags(sections: &[Section]) -> Vec<bool> {
    let mut skipping_level: Option<usize> = None;
    sections
        .iter()
        .map(|section| {
            if skipping_level.is_some_and(|level| section.level > level) {
                return true;
            }
            skipping_level = is_references_heading(&section.name).then_some(section.level);
            skipping_level.is_some()
        })
        .collect()
}

/// True for `References`, `6. REFERENCES`, `V. Reference`, `Bibliography:` and kin.
/// `*`/`_` are removed first, so bold or italic wrappers do not matter.
pub fn is_references_heading(name: &str) -> bool {
    let plain: String = name.chars().filter(|c| !matches!(c, '*' | '_')).collect();
    let without_number: &str = strip_leading_number(plain.trim());
    let bare: String = without_number
        .trim_end_matches(['.', ':', ' ', '\t'])
        .to_lowercase();
    REFERENCES_NAMES.contains(&bare.as_str())
}

/// Removes a leading `6.`, `6.1` or `V.` token. A token is digits and dots, or
/// uppercase Roman numeral letters, and must be followed by whitespace.
fn strip_leading_number(heading: &str) -> &str {
    match heading.split_once(char::is_whitespace) {
        Some((token, rest)) if is_number_token(token) => rest.trim_start(),
        _ => heading,
    }
}

fn is_number_token(token: &str) -> bool {
    let bare: &str = token.trim_end_matches('.');
    let is_arabic: bool = bare.chars().any(|c| c.is_ascii_digit())
        && bare.chars().all(|c| c.is_ascii_digit() || c == '.');
    let is_roman: bool = !bare.is_empty() && bare.chars().all(|c| ROMAN_NUMERAL_CHARS.contains(c));
    is_arabic || is_roman
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::Block;

    fn section(name: &str, level: usize) -> Section {
        Section {
            name: name.to_string(),
            level,
            blocks: vec![Block::Paragraph(format!("text of {name}"))],
        }
    }

    fn kept_names(sections: Vec<Section>) -> Vec<String> {
        drop_references(sections)
            .into_iter()
            .map(|kept| kept.name)
            .collect()
    }

    #[test]
    fn flags_mark_references_and_their_deeper_sections() {
        let sections = vec![
            section("Body", 2),
            section("References", 2),
            section("14", 3),
            section("Appendix", 2),
        ];
        assert_eq!(references_flags(&sections), [false, true, true, false]);
    }

    #[test]
    fn references_forms_are_skipped() {
        for name in [
            "References",
            "REFERENCES",
            "6. REFERENCES",
            "V. REFERENCE",
            "Bibliography",
            "Referências",
            "Works Cited",
            "7 References",
            "References:",
            "REFERENCES.",
            "Reference",
        ] {
            assert!(is_references_heading(name), "{name}");
        }
    }

    #[test]
    fn other_headings_are_not_references() {
        for name in [
            "2. Literature Review",
            "B.1 REFERENCES FOR TABLE 1",
            "Reference Frames",
            "Related Work",
            "",
            "6.",
            "Cross References",
        ] {
            assert!(!is_references_heading(name), "{name}");
        }
    }

    #[test]
    fn references_section_is_removed() {
        let sections = vec![
            section("Intro", 1),
            section("References", 2),
            section("Tail", 1),
        ];
        assert_eq!(kept_names(sections), ["Intro", "Tail"]);
    }

    #[test]
    fn skip_stops_at_same_level() {
        let sections = vec![
            section("References", 2),
            section("Appendix A", 2),
            section("Detail", 3),
        ];
        assert_eq!(kept_names(sections), ["Appendix A", "Detail"]);
    }

    #[test]
    fn skip_stops_at_higher_level() {
        let sections = vec![section("References", 3), section("Appendix", 1)];
        assert_eq!(kept_names(sections), ["Appendix"]);
    }

    #[test]
    fn deeper_heading_inside_references_skipped() {
        let sections = vec![
            section("Body", 2),
            section("References", 2),
            section("14", 3),
            section("Running header", 4),
            section("Appendix", 2),
        ];
        assert_eq!(kept_names(sections), ["Body", "Appendix"]);
    }

    #[test]
    fn every_references_section_skipped() {
        let sections = vec![
            section("A", 1),
            section("References", 2),
            section("B", 1),
            section("References", 2),
            section("C", 1),
            section("REFERENCES", 1),
        ];
        assert_eq!(kept_names(sections), ["A", "B", "C"]);
    }

    #[test]
    fn no_references_heading_keeps_all() {
        let sections = vec![section("", 0), section("Intro", 1), section("Method", 2)];
        assert_eq!(kept_names(sections), ["", "Intro", "Method"]);
    }

    #[test]
    fn references_as_last_section_runs_to_end() {
        let sections = vec![
            section("Body", 1),
            section("References", 1),
            section("1", 2),
        ];
        assert_eq!(kept_names(sections), ["Body"]);
    }
}
