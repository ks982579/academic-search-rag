//! Pure parser for the repo `.env`. It must read values exactly as bash `source` does,
//! because `scripts/start-db.sh` created the root password that way. Anything bash
//! would change is an error.

use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub struct EnvSyntaxError {
    pub line: usize,
    pub reason: String,
}

const UNQUOTED_FORBIDDEN: &str = " \t\r\n#$\\`'\";&|<>()*?[]{}!~";
const DOUBLE_QUOTED_FORBIDDEN: &str = "$\\`\"";
const QUOTING_ADVICE: &str = "use single quotes around the value";

pub fn parse_env_file(contents: &str) -> Result<HashMap<String, String>, EnvSyntaxError> {
    let mut values: HashMap<String, String> = HashMap::new();
    // Not `lines()`: it strips the `\r` of `\r\n`, but bash keeps it in the value.
    for (index, line) in contents.split('\n').enumerate() {
        let line_number: usize = index + 1;
        let parsed = parse_line(line).map_err(|reason| EnvSyntaxError {
            line: line_number,
            reason,
        })?;
        if let Some((key, value)) = parsed {
            values.insert(key, value);
        }
    }
    Ok(values)
}

fn parse_line(line: &str) -> Result<Option<(String, String)>, String> {
    // Only spaces and tabs are trimmed: a stray `\r` must reach the value check.
    let line: &str = line.trim_matches([' ', '\t']);
    if line.is_empty() || line.starts_with('#') {
        return Ok(None);
    }
    let assignment: &str = line.strip_prefix("export ").unwrap_or(line).trim_start();
    let (key, raw_value) = assignment
        .split_once('=')
        .ok_or_else(|| "expected KEY=value".to_string())?;
    if !is_valid_key(key) {
        // The text left of `=` may be a fragment of a multi-line secret: never echo it.
        return Err("invalid variable name".to_string());
    }
    Ok(Some((key.to_string(), parse_value(raw_value)?)))
}

fn is_valid_key(key: &str) -> bool {
    let mut characters = key.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn parse_value(raw: &str) -> Result<String, String> {
    if let Some(inner) = strip_quotes(raw, '\'') {
        return reject_if_contains(inner, "'", raw);
    }
    if let Some(inner) = strip_quotes(raw, '"') {
        return reject_if_contains(inner, DOUBLE_QUOTED_FORBIDDEN, raw);
    }
    reject_if_contains(raw, UNQUOTED_FORBIDDEN, raw)
}

fn strip_quotes(raw: &str, quote: char) -> Option<&str> {
    raw.strip_prefix(quote)?.strip_suffix(quote)
}

/// The value itself is never echoed: it may be the password.
fn reject_if_contains(value: &str, forbidden: &str, raw: &str) -> Result<String, String> {
    if value.chars().any(|c| forbidden.contains(c)) || is_unbalanced_quote(raw) {
        Err(format!("value would be changed by bash; {QUOTING_ADVICE}"))
    } else {
        Ok(value.to_string())
    }
}

fn is_unbalanced_quote(raw: &str) -> bool {
    let starts_quoted: bool = raw.starts_with(['\'', '"']);
    let fully_quoted: bool = strip_quotes(raw, '\'').is_some() || strip_quotes(raw, '"').is_some();
    starts_quoted && !(fully_quoted && raw.len() >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value_of(contents: &str, key: &str) -> Option<String> {
        parse_env_file(contents).expect(contents).get(key).cloned()
    }

    #[test]
    fn accepted_forms() {
        let table: Vec<(&str, &str)> = vec![
            ("P=abc", "abc"),
            ("export P=abc", "abc"),
            ("P=\"abc\"", "abc"),
            ("P=\"a b #c\"", "a b #c"),
            ("P='a$b #c'", "a$b #c"),
            ("P='a\\b`c\"d'", "a\\b`c\"d"),
            ("P=", ""),
            ("P=''", ""),
            ("P=a=b", "a=b"),
            ("P='~'", "~"),
            ("P=\"~/x\"", "~/x"),
            ("  P=abc  ", "abc"),
        ];
        for (line, expected) in table {
            assert_eq!(value_of(line, "P").as_deref(), Some(expected), "{line}");
        }
    }

    #[test]
    fn rejected_forms_report_line_number_and_advice() {
        let table: Vec<&str> = vec![
            "P=a b",
            "P=a#b",
            "P=a$b",
            "P=a\\b",
            "P=a`b",
            "P=a'b",
            "P=a\"b",
            "P=a;b",
            "P=~",
            "P=~/x",
            "P=a:~",
            "P=a\rb",
            "P=\"a$b\"",
            "P=\"a`b\"",
            "P=\"a\\b\"",
            "P=\"a\"b\"",
            "P=\"abc",
            "P='abc",
            "P='a'b'",
            "P='a'b",
            "P=\"a\" # note",
            "not a line",
            "1BAD=x",
            "=x",
        ];
        for line in table {
            let contents: String = format!("# header\n\n{line}\n");
            let error: EnvSyntaxError = parse_env_file(&contents).expect_err(line);
            assert_eq!(error.line, 3, "{line}");
        }
        let error: EnvSyntaxError = parse_env_file("P=a b").unwrap_err();
        assert!(error.reason.contains("single quotes"), "{}", error.reason);
    }

    #[test]
    fn skips_blank_lines_and_comments_and_keeps_all_keys() {
        let contents = "# c\n\nA=1\n  # indented comment\nB='2'\n";
        let parsed: HashMap<String, String> = parse_env_file(contents).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed["A"], "1");
        assert_eq!(parsed["B"], "2");
    }

    #[test]
    fn crlf_line_ending_is_rejected_because_bash_keeps_the_carriage_return() {
        let error: EnvSyntaxError = parse_env_file("SURREAL_PASS=abc\r\n").unwrap_err();
        assert_eq!(error.line, 1);
        let error: EnvSyntaxError = parse_env_file("A=1\nB='x'\r\n").unwrap_err();
        assert_eq!(error.line, 2);
    }

    #[test]
    fn last_line_without_newline_and_empty_final_line_still_parse() {
        assert_eq!(value_of("P=abc", "P").as_deref(), Some("abc"));
        assert_eq!(value_of("P=abc\n", "P").as_deref(), Some("abc"));
        assert_eq!(value_of("P=abc\n\n", "P").as_deref(), Some("abc"));
    }

    #[test]
    fn malformed_line_never_echoes_secret_fragments() {
        let contents = "SURREAL_PASS=\"zq9x\nw y=k7\"\n";
        let error: EnvSyntaxError = parse_env_file(contents).unwrap_err();
        assert_eq!(error.line, 1);
        for fragment in ["zq9x", "w y", "k7"] {
            assert!(!error.reason.contains(fragment), "{}", error.reason);
        }
        let error: EnvSyntaxError = parse_env_file("A=1\nw y=k7\n").unwrap_err();
        assert_eq!(error.line, 2);
        assert!(!error.reason.contains("w y"), "{}", error.reason);
    }

    #[test]
    fn later_assignment_wins_like_bash() {
        assert_eq!(value_of("P=1\nP=2\n", "P").as_deref(), Some("2"));
    }
}
