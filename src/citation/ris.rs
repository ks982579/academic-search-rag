//! RIS reader. Hand-written: no maintained small RIS crate exists.

use super::{CitationFields, SourceError, clean_title};

/// Reads title, authors and year from one RIS record. Text after the first
/// `ER  -` is ignored (some files carry an APA citation there).
pub fn parse_ris(text: &str) -> Result<CitationFields, SourceError> {
    let text: &str = text.strip_prefix(BYTE_ORDER_MARK).unwrap_or(text);
    let tagged_values: Vec<(String, String)> = read_tagged_values(text);
    if tagged_values.is_empty() {
        return Err(SourceError("no RIS tag lines found".into()));
    }
    let title: Option<String> = first_value(&tagged_values, "TI")
        .or_else(|| first_value(&tagged_values, "T1"))
        .map(|raw| clean_title(&raw))
        .filter(|title| !title.is_empty());
    let authors: Vec<String> = tagged_values
        .iter()
        .filter(|(tag, _)| tag == "AU")
        .map(|(_, value)| value.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect();
    Ok(CitationFields {
        title,
        authors,
        year: YEAR_TAGS
            .iter()
            .find_map(|tag| first_value(&tagged_values, tag).and_then(|raw| find_year(&raw))),
    })
}

/// Year tags in priority order. PY is the publication year; DA and Y1 are looser.
const YEAR_TAGS: [&str; 3] = ["PY", "DA", "Y1"];
const BYTE_ORDER_MARK: char = '\u{feff}';
const END_OF_RECORD_TAG: &str = "ER";
const YEAR_DIGITS: usize = 4;

/// `(tag, value)` per field, in file order, with wrapped lines joined by one space.
fn read_tagged_values(text: &str) -> Vec<(String, String)> {
    let mut tagged_values: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        match split_tag_line(line) {
            Some((tag, _)) if tag == END_OF_RECORD_TAG => break,
            Some((tag, value)) => tagged_values.push((tag.to_string(), value.trim().to_string())),
            None => append_continuation(&mut tagged_values, line),
        }
    }
    tagged_values
}

/// Splits `XX  - value` into tag and value.
fn split_tag_line(line: &str) -> Option<(&str, &str)> {
    let tag: &str = line.get(..2)?;
    let tag_is_valid: bool = tag
        .chars()
        .all(|character| character.is_ascii_uppercase() || character.is_ascii_digit());
    let separator: &str = line.get(2..5)?;
    if !tag_is_valid || separator != "  -" {
        return None;
    }
    let value: &str = line.get(5..)?;
    if !value.is_empty() && !value.starts_with(' ') {
        return None;
    }
    Some((tag, value))
}

fn append_continuation(tagged_values: &mut [(String, String)], line: &str) {
    let is_indented: bool = line.starts_with([' ', '\t']);
    let continuation: &str = line.trim();
    if let (true, false, Some((_, value))) = (
        is_indented,
        continuation.is_empty(),
        tagged_values.last_mut(),
    ) {
        if !value.is_empty() {
            value.push(' ');
        }
        value.push_str(continuation);
    }
}

fn first_value(tagged_values: &[(String, String)], wanted_tag: &str) -> Option<String> {
    tagged_values
        .iter()
        .find(|(tag, value)| tag == wanted_tag && !value.is_empty())
        .map(|(_, value)| value.clone())
}

/// First run of exactly four digits: `2020/10/21/20201021` gives 2020, `May 2009` gives 2009.
fn find_year(raw: &str) -> Option<i64> {
    raw.split(|character: char| !character.is_ascii_digit())
        .find(|digits| digits.len() == YEAR_DIGITS)
        .and_then(|digits| digits.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(text: &str) -> CitationFields {
        parse_ris(text).expect("fields")
    }

    #[test]
    fn parses_title_authors_year() {
        let text = "TY  - JOUR\nTI  - Deliberation and the rest\nAU  - Smith, Jane\nAU  - Lee, Bo\nAU  - Ann Kim\nPY  - 2017\nER  - \n";
        let fields = parse_ok(text);
        assert_eq!(fields.title.as_deref(), Some("Deliberation and the rest"));
        assert_eq!(fields.authors, ["Smith, Jane", "Lee, Bo", "Ann Kim"]);
        assert_eq!(fields.year, Some(2017));
    }

    #[test]
    fn uses_t1_when_ti_absent() {
        let fields = parse_ok("TY  - GEN\nT1  - Only T1 here\nPY  - 2020\nER  - \n");
        assert_eq!(fields.title.as_deref(), Some("Only T1 here"));
    }

    #[test]
    fn ti_wins_over_t1() {
        let fields = parse_ok("TY  - GEN\nT1  - Second\nTI  - First\nER  - \n");
        assert_eq!(fields.title.as_deref(), Some("First"));
    }

    #[test]
    fn year_from_y1_with_suffix() {
        let fields = parse_ok("TI  - T\nY1  - 2020/10/21/20201021\nER  - \n");
        assert_eq!(fields.year, Some(2020));
    }

    #[test]
    fn year_from_free_text_y1() {
        let fields = parse_ok("TI  - T\nY1  - May 2009\nER  - \n");
        assert_eq!(fields.year, Some(2009));
    }

    #[test]
    fn year_from_da_with_empty_parts() {
        let fields = parse_ok("TI  - T\nDA  - 2018//\nER  - \n");
        assert_eq!(fields.year, Some(2018));
    }

    #[test]
    fn py_wins_over_da_and_y1() {
        let fields = parse_ok("TI  - T\nY1  - 2019\nDA  - 2020/01/01\nPY  - 2021\nER  - \n");
        assert_eq!(fields.year, Some(2021));
    }

    #[test]
    fn da_wins_over_y1_when_py_has_no_year() {
        let fields = parse_ok("TI  - T\nY1  - 2019\nDA  - 2020/01/01\nPY  - \nER  - \n");
        assert_eq!(fields.year, Some(2020));
    }

    #[test]
    fn no_year_gives_none() {
        let fields = parse_ok("TI  - T\nAU  - A\nER  - \n");
        assert_eq!(fields.year, None);
    }

    #[test]
    fn eight_digit_run_is_not_a_year() {
        let fields = parse_ok("TI  - T\nY1  - 20201021\nER  - \n");
        assert_eq!(fields.year, None);
    }

    #[test]
    fn joins_wrapped_lines() {
        let text = "TY  - CPAPER\nTI  - A long title that\n  wraps onto\n  three lines\nT2  - Proceedings of\n  a conference\nER  - \n";
        let fields = parse_ok(text);
        assert_eq!(
            fields.title.as_deref(),
            Some("A long title that wraps onto three lines")
        );
    }

    #[test]
    fn ignores_text_after_er() {
        let text = "TY  - JOUR\nTI  - Real title\nAU  - Real, Author\nER  - \n\nOther, A. (2020). Fake title. TI  - not a tag\nAU  - Not, Real\nPY  - 1999\n";
        let fields = parse_ok(text);
        assert_eq!(fields.title.as_deref(), Some("Real title"));
        assert_eq!(fields.authors, ["Real, Author"]);
        assert_eq!(fields.year, None);
    }

    #[test]
    fn handles_crlf() {
        let text =
            "TY  - JOUR\r\nTI  - Windows title\r\nAU  - Smith, Jane\r\nPY  - 2017\r\nER  - \r\n";
        let fields = parse_ok(text);
        assert_eq!(fields.title.as_deref(), Some("Windows title"));
        assert_eq!(fields.authors, ["Smith, Jane"]);
        assert_eq!(fields.year, Some(2017));
    }

    #[test]
    fn drops_empty_authors_and_trims() {
        let fields =
            parse_ok("TI  - T\nAU  -   Padded, Name  \nAU  - \nAU  - Second, One\nER  - \n");
        assert_eq!(fields.authors, ["Padded, Name", "Second, One"]);
    }

    #[test]
    fn cleans_scp_markup_in_title() {
        let fields = parse_ok("TI  - Using <scp>LLM</scp> tools\nER  - \n");
        assert_eq!(fields.title.as_deref(), Some("Using LLM tools"));
    }

    #[test]
    fn missing_title_gives_none() {
        let fields = parse_ok("TY  - GEN\nAU  - A\nER  - \n");
        assert_eq!(fields.title, None);
    }

    #[test]
    fn record_without_er_is_still_read() {
        let fields = parse_ok("TI  - No end\nPY  - 2001\n");
        assert_eq!(fields.title.as_deref(), Some("No end"));
        assert_eq!(fields.year, Some(2001));
    }

    #[test]
    fn empty_title_gives_none() {
        assert_eq!(parse_ok("TI  - \nAU  - A\nER  - \n").title, None);
    }

    #[test]
    fn title_empty_after_cleanup_gives_none() {
        assert_eq!(parse_ok("TI  - <scp></scp>\nER  - \n").title, None);
    }

    #[test]
    fn no_space_after_dash_is_not_a_tag() {
        let fields = parse_ok("TI  - Real\nAU  -X Not A Tag\nER  - \n");
        assert!(fields.authors.is_empty());
    }

    #[test]
    fn text_without_tag_lines_is_error() {
        assert!(parse_ris("<html><body>Not RIS</body></html>\n").is_err());
    }

    #[test]
    fn empty_text_is_error() {
        assert!(parse_ris("").is_err());
    }

    #[test]
    fn leading_bom_is_stripped() {
        let fields = parse_ok("\u{feff}TI  - With BOM\nER  - \n");
        assert_eq!(fields.title.as_deref(), Some("With BOM"));
    }
}
