//! Reader for the YAML front matter of `paper.md`. Hand-written: it needs two
//! one-line keys, so no YAML crate.

use super::{CitationFields, SourceError, clean_title};

/// Reads `title:` and `author:` between the first two `---` lines.
/// Values must be one line: double-quoted, single-quoted or plain. The year is
/// always empty: front matter has no year key.
pub fn parse_front_matter(text: &str) -> Result<CitationFields, SourceError> {
    let lines: Vec<&str> = front_matter_lines(text)?;
    let title: Option<String> = key_value(&lines, "title")?
        .map(|raw| clean_title(&raw))
        .filter(|title| !title.is_empty());
    let authors: Vec<String> = key_value(&lines, "author")?
        .map(|raw| split_authors(&raw))
        .unwrap_or_default();
    Ok(CitationFields {
        title,
        authors,
        year: None,
    })
}

const FENCE: &str = "---";

fn front_matter_lines(text: &str) -> Result<Vec<&str>, SourceError> {
    let split: FrontMatterSplit = split_front_matter(text);
    match split.inside {
        Some(inside) => Ok(inside.lines().map(|line| line.trim_end()).collect()),
        None if split.unclosed => Err(SourceError("front matter is not closed by ---".into())),
        None => Err(SourceError("no front matter: first line is not ---".into())),
    }
}

/// Where front matter ends. `inside` is the text between the two `---` lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontMatterSplit<'a> {
    pub inside: Option<&'a str>,
    /// Byte offset in the text where the body starts: after the closing `---`
    /// line; without closed front matter, after a leading BOM (else 0).
    pub body_start: usize,
    /// First line is `---` but no closing `---` follows.
    pub unclosed: bool,
}

const BYTE_ORDER_MARK: &str = "\u{feff}";

/// The one place that knows the front matter fence rule. Missing or unclosed
/// front matter is not front matter, so the whole text is body. A leading BOM is
/// skipped: editors add it and it would hide the first `---`.
pub fn split_front_matter(text: &str) -> FrontMatterSplit<'_> {
    let bom_len: usize = if text.starts_with(BYTE_ORDER_MARK) {
        BYTE_ORDER_MARK.len()
    } else {
        0
    };
    let mut lines = text[bom_len..].split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| line.trim_end() == FENCE) else {
        return FrontMatterSplit {
            inside: None,
            body_start: bom_len,
            unclosed: false,
        };
    };
    let inside_start: usize = bom_len + first.len();
    let mut body_start: usize = inside_start;
    for line in lines {
        let inside_end: usize = body_start;
        body_start += line.len();
        if line.trim_end() == FENCE {
            return FrontMatterSplit {
                inside: Some(&text[inside_start..inside_end]),
                body_start,
                unclosed: false,
            };
        }
    }
    FrontMatterSplit {
        inside: None,
        body_start: bom_len,
        unclosed: true,
    }
}

/// Value of a top-level `key:` line, or `None` when the key is absent.
fn key_value(lines: &[&str], key: &str) -> Result<Option<String>, SourceError> {
    let prefix: String = format!("{key}:");
    lines
        .iter()
        .find_map(|line| line.strip_prefix(prefix.as_str()))
        .map(|raw| parse_value(raw.trim(), key))
        .transpose()
}

fn parse_value(raw: &str, key: &str) -> Result<String, SourceError> {
    let unsupported = || SourceError(format!("unsupported value shape for {key}: {raw}"));
    for quote in ['"', '\''] {
        if let Some(after_open) = raw.strip_prefix(quote) {
            let inner: &str = after_open.strip_suffix(quote).ok_or_else(unsupported)?;
            let has_escape: bool = inner.contains(quote) || inner.contains('\\');
            return if has_escape {
                Err(unsupported())
            } else {
                Ok(inner.to_string())
            };
        }
    }
    let starts_like_yaml_syntax: bool =
        raw.starts_with(['[', '{', '|', '>', '&', '*', '!', '%', '@', '`']);
    if raw.is_empty() || starts_like_yaml_syntax {
        return Err(unsupported());
    }
    Ok(raw.to_string())
}

/// `;` separates names when present, so `Last, First` pairs survive.
fn split_authors(raw: &str) -> Vec<String> {
    let names: Vec<&str> = if raw.contains(';') {
        raw.split(';').collect()
    } else {
        raw.split(" and ")
            .flat_map(|part| part.split(','))
            .collect()
    };
    names
        .into_iter()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body_of(text: &str) -> &str {
        &text[split_front_matter(text).body_start..]
    }

    fn document(front_matter_lines: &str) -> String {
        format!("---\n{front_matter_lines}---\n\nBody text.\n")
    }

    #[test]
    fn body_starts_after_closing_fence() {
        let text = "---\ntitle: \"T\"\n---\nBody 4417.\n\nMore.\n";
        assert_eq!(body_of(text), "Body 4417.\n\nMore.\n");
    }

    #[test]
    fn body_handles_crlf_fences() {
        let text = "---\r\ntitle: T\r\n---\r\nBody 4417.\r\n";
        assert_eq!(body_of(text), "Body 4417.\r\n");
    }

    #[test]
    fn body_of_unclosed_front_matter_is_whole_text() {
        let text = "---\ntitle: \"No end\"\nBody text.\n";
        assert_eq!(body_of(text), text);
    }

    #[test]
    fn body_without_front_matter_is_whole_text() {
        let text = "# Heading\n\n---\nnot front matter\n---\n";
        assert_eq!(body_of(text), text);
    }

    #[test]
    fn body_of_closed_front_matter_without_body_is_empty() {
        assert_eq!(body_of("---\ntitle: T\n---"), "");
    }

    #[test]
    fn body_skips_leading_bom() {
        let text = "\u{feff}---\ntitle: \"T\"\n---\nBody 4417.\n";
        assert_eq!(body_of(text), "Body 4417.\n");
        assert_eq!(
            parse_front_matter(text).unwrap().title.as_deref(),
            Some("T")
        );
    }

    #[test]
    fn bom_without_front_matter_is_dropped_from_body() {
        assert_eq!(body_of("\u{feff}# Heading\n"), "# Heading\n");
    }

    #[test]
    fn unclosed_front_matter_is_flagged() {
        assert!(split_front_matter("---\ntitle: T\nBody\n").unclosed);
        assert!(!split_front_matter("# Heading\n").unclosed);
        assert!(!split_front_matter("---\ntitle: T\n---\nBody\n").unclosed);
    }

    #[test]
    fn reads_title_and_semicolon_authors() {
        let text = document(
            "title: \"A Paper: with colon\"\nauthor: \"Barraza, Paula;Gillan, Douglas;Ann Lee; Bo Kim\"\npages: 12\n",
        );
        let fields = parse_front_matter(&text).unwrap();
        assert_eq!(fields.title.as_deref(), Some("A Paper: with colon"));
        assert_eq!(
            fields.authors,
            ["Barraza, Paula", "Gillan, Douglas", "Ann Lee", "Bo Kim"]
        );
        assert_eq!(fields.year, None);
    }

    #[test]
    fn splits_comma_and_and() {
        let text = document("title: T\nauthor: \"Daan van Esch, Richard Sproat and Ross Irwin\"\n");
        let fields = parse_front_matter(&text).unwrap();
        assert_eq!(
            fields.authors,
            ["Daan van Esch", "Richard Sproat", "Ross Irwin"]
        );
    }

    #[test]
    fn splits_comma_without_space() {
        let text = document("title: T\nauthor: \"Ross Irwin,Spyridon Samothrakis\"\n");
        let fields = parse_front_matter(&text).unwrap();
        assert_eq!(fields.authors, ["Ross Irwin", "Spyridon Samothrakis"]);
    }

    #[test]
    fn single_author_stays_whole() {
        let text = document("title: T\nauthor: \"Ann Lee\"\n");
        let fields = parse_front_matter(&text).unwrap();
        assert_eq!(fields.authors, ["Ann Lee"]);
    }

    #[test]
    fn semicolon_wins_over_comma() {
        let text = document("title: T\nauthor: \"Barraza, Paula;Gillan, Douglas\"\n");
        let fields = parse_front_matter(&text).unwrap();
        assert_eq!(fields.authors, ["Barraza, Paula", "Gillan, Douglas"]);
    }

    #[test]
    fn no_author_key_gives_empty() {
        let text = document("title: \"Only a title\"\n");
        let fields = parse_front_matter(&text).unwrap();
        assert_eq!(fields.title.as_deref(), Some("Only a title"));
        assert!(fields.authors.is_empty());
    }

    #[test]
    fn no_title_key_gives_none() {
        let text = document("author: \"Ann Lee\"\n");
        assert_eq!(parse_front_matter(&text).unwrap().title, None);
    }

    #[test]
    fn accepts_single_quoted_and_plain_values() {
        let single = parse_front_matter(&document("title: 'Single quoted'\n")).unwrap();
        let plain = parse_front_matter(&document("title: Plain value\n")).unwrap();
        assert_eq!(single.title.as_deref(), Some("Single quoted"));
        assert_eq!(plain.title.as_deref(), Some("Plain value"));
    }

    #[test]
    fn handles_crlf() {
        let text = "---\r\ntitle: \"Windows\"\r\nauthor: \"Ann Lee\"\r\n---\r\nBody\r\n";
        let fields = parse_front_matter(text).unwrap();
        assert_eq!(fields.title.as_deref(), Some("Windows"));
        assert_eq!(fields.authors, ["Ann Lee"]);
    }

    #[test]
    fn cleans_html_in_title() {
        let fields =
            parse_front_matter(&document("title: \"Using <scp>LLM</scp> tools\"\n")).unwrap();
        assert_eq!(fields.title.as_deref(), Some("Using LLM tools"));
    }

    #[test]
    fn ignores_keys_after_closing_line() {
        let text = "---\ntitle: \"Real\"\n---\ntitle: \"Body line\"\nauthor: \"Body Author\"\n";
        let fields = parse_front_matter(text).unwrap();
        assert_eq!(fields.title.as_deref(), Some("Real"));
        assert!(fields.authors.is_empty());
    }

    #[test]
    fn unclosed_is_error() {
        let result = parse_front_matter("---\ntitle: \"No end\"\nBody text.\n");
        assert!(result.is_err());
    }

    #[test]
    fn missing_front_matter_is_error() {
        assert!(parse_front_matter("# Just a heading\n").is_err());
    }

    #[test]
    fn unterminated_quote_is_error() {
        assert!(parse_front_matter(&document("title: \"Broken\n")).is_err());
    }

    #[test]
    fn multi_line_value_is_error() {
        assert!(parse_front_matter(&document("title: >\n  folded text\n")).is_err());
    }

    #[test]
    fn empty_title_gives_none() {
        assert_eq!(
            parse_front_matter(&document("title: \"\"\n"))
                .unwrap()
                .title,
            None
        );
    }

    #[test]
    fn title_empty_after_cleanup_gives_none() {
        let text = document("title: \"<scp></scp>\"\n");
        assert_eq!(parse_front_matter(&text).unwrap().title, None);
    }
}
