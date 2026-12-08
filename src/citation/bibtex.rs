//! BibTeX reader. The only file that imports `biblatex`.

use biblatex::{Bibliography, ChunksExt, DateValue, Datetime, Entry, PermissiveType, Person};

use super::{CitationFields, SourceError, clean_title};

/// biblatex rejects a whole file on these month spellings, which real
/// citation.bib files use; only the exact case seen is defined.
const MONTH_DEFINITIONS: &str =
    "@string{Sept = \"September\"}\n@string{June = \"June\"}\n@string{July = \"July\"}\n";

/// Reads title, authors and year from the first entry of a `.bib` text.
/// Later entries are ignored: a paper folder's bib describes one paper.
pub fn parse_bibtex(text: &str) -> Result<CitationFields, SourceError> {
    let text_with_months: String = format!("{MONTH_DEFINITIONS}{text}");
    let bibliography: Bibliography =
        Bibliography::parse(&text_with_months).map_err(|error| SourceError(error.to_string()))?;
    let entry: &Entry = bibliography
        .iter()
        .next()
        .ok_or_else(|| SourceError("no entries in bib file".into()))?;
    Ok(CitationFields {
        title: read_title(entry),
        authors: read_authors(entry),
        year: read_year(entry),
    })
}

fn read_title(entry: &Entry) -> Option<String> {
    let title: String = clean_title(&entry.title().ok()?.format_verbatim());
    (!title.is_empty()).then_some(title)
}

fn read_authors(entry: &Entry) -> Vec<String> {
    let people: Vec<Person> = entry.author().unwrap_or_default();
    people
        .iter()
        .filter(|person| !is_others_marker(person))
        .map(format_person)
        .filter(|name| !name.is_empty())
        .collect()
}

/// `and others` parses as a person named `others`: not a real author.
fn is_others_marker(person: &Person) -> bool {
    person.name == "others"
        && person.given_name.is_empty()
        && person.prefix.is_empty()
        && person.suffix.is_empty()
}

/// `prefix Last, Given, suffix`, empty parts omitted: `van Esch, Daan`.
fn format_person(person: &Person) -> String {
    let family_name: String = [person.prefix.as_str(), person.name.as_str()]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<&str>>()
        .join(" ");
    [
        family_name.as_str(),
        person.given_name.as_str(),
        person.suffix.as_str(),
    ]
    .iter()
    .filter(|part| !part.is_empty())
    .copied()
    .collect::<Vec<&str>>()
    .join(", ")
}

/// Year only: biblatex months are zero-based, so month is never read.
fn read_year(entry: &Entry) -> Option<i64> {
    let PermissiveType::Typed(date) = entry.date().ok()? else {
        return None;
    };
    let datetime: Datetime = match date.value {
        DateValue::At(start)
        | DateValue::After(start)
        | DateValue::Before(start)
        | DateValue::Between(start, _) => start,
    };
    Some(i64::from(datetime.year))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_escapes_and_braces() {
        let text = "@inproceedings{k,\n  title = {Speech by {{BLEU}} and Bj{\\\"o}rn},\n  author = {Smith, Jane and Bj{\\\"o}rn Ek},\n  year = {2018}\n}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.title.as_deref(), Some("Speech by BLEU and Björn"));
        assert_eq!(fields.authors, ["Smith, Jane", "Ek, Björn"]);
        assert_eq!(fields.year, Some(2018));
    }

    #[test]
    fn keeps_name_prefix() {
        let text =
            "@misc{k, title = {T}, author = {Daan van Esch and Richard Sproat}, year = {2017}}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.authors, ["van Esch, Daan", "Sproat, Richard"]);
    }

    #[test]
    fn keeps_name_suffix() {
        let text = "@misc{k, title = {T}, author = {Smith, Jr., John}, year = {2017}}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.authors, ["Smith, John, Jr."]);
    }

    #[test]
    fn corporate_author_in_braces() {
        let text = "@misc{k, title = {T}, author = {{World Health Organization}}, year = {2017}}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.authors, ["World Health Organization"]);
    }

    #[test]
    fn year_from_date_field() {
        let text = "@article{k, title = {T}, author = {A, B}, date = {2019-05-03}}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.year, Some(2019));
    }

    #[test]
    fn month_macro_concatenation_parses() {
        let text = "@inproceedings{k, title = {T}, author = {A, B}, year = {2019}, month = aug # \" 8-12\"}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.year, Some(2019));
    }

    #[test]
    fn missing_fields_stay_empty() {
        let fields = parse_bibtex("@misc{k, note = {nothing}}").unwrap();
        assert_eq!(fields, CitationFields::default());
    }

    #[test]
    fn uses_first_entry_only() {
        let text =
            "@misc{a, title = {First}, year = {2001}}\n@misc{b, title = {Second}, year = {2002}}";
        let fields = parse_bibtex(text).unwrap();
        assert_eq!(fields.title.as_deref(), Some("First"));
        assert_eq!(fields.year, Some(2001));
    }

    #[test]
    fn parse_error_is_an_error_value() {
        assert!(parse_bibtex("@article{k, title = {unclosed").is_err());
    }

    #[test]
    fn no_entries_is_an_error_value() {
        assert!(parse_bibtex("% only a comment\n").is_err());
    }

    #[test]
    fn accepts_sept_june_july_month_names() {
        for month in ["Sept", "June", "July"] {
            let text = format!(
                "@inproceedings{{k,\n  title = {{T}},\n  year = {{2019}},\n  month = {month},\n  pages = {{306-310}}\n}}"
            );
            let fields = parse_bibtex(&text).unwrap_or_else(|error| panic!("{month}: {error}"));
            assert_eq!(fields.year, Some(2019), "{month}");
        }
    }

    #[test]
    fn drops_others_author() {
        let text = "@misc{k, title = {T}, author = {Smith, John and others}, year = {2017}}";
        assert_eq!(parse_bibtex(text).unwrap().authors, ["Smith, John"]);
    }

    #[test]
    fn keeps_author_whose_name_contains_others() {
        let text = "@misc{k, title = {T}, author = {Smith, Others}, year = {2017}}";
        assert_eq!(parse_bibtex(text).unwrap().authors, ["Smith, Others"]);
    }
}
