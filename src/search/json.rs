//! The JSON listing for the skill: the output side of `serde_json` (`embed::ollama` reads it).

use serde::Serialize;

use super::preview::preview;
use crate::db::SearchHit;

/// The contract with the skill (ACSRCH-00007); renaming a field breaks it.
#[derive(Serialize)]
struct JsonHit<'a> {
    rank: usize,
    score: f64,
    title: &'a str,
    authors: &'a [String],
    year: Option<i64>,
    section: &'a str,
    folder: &'a str,
    paper: String,
    position: usize,
    text: String,
}

/// Compact, one array. `full_text` keeps passages as stored; otherwise they are previews.
pub fn format_json(hits: &[SearchHit], full_text: bool) -> String {
    let objects: Vec<JsonHit> = hits
        .iter()
        .enumerate()
        .map(|(index, hit)| to_json_hit(index + 1, hit, full_text))
        .collect();
    serde_json::to_string(&objects).expect("plain strings and numbers always serialise")
}

fn to_json_hit(rank: usize, hit: &SearchHit, full_text: bool) -> JsonHit<'_> {
    JsonHit {
        rank,
        score: hit.score,
        title: &hit.title,
        authors: &hit.authors,
        year: hit.year,
        section: &hit.section,
        folder: &hit.folder,
        paper: format!("{}/paper.md", hit.folder),
        position: hit.position,
        text: if full_text {
            hit.text.clone()
        } else {
            preview(&hit.text)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::sample::hit;
    use super::*;

    fn parse(output: &str) -> serde_json::Value {
        serde_json::from_str(output).expect("output is one JSON document")
    }

    #[test]
    fn json_keeps_order_preview_all_authors() {
        let mut first = hit("First", &"word ".repeat(200));
        first.authors = (0..22).map(|n| format!("Author {n}")).collect();
        let hits = vec![first, hit("Second", "Short text.")];
        let value = parse(&format_json(&hits, false));
        let array = value.as_array().unwrap();
        assert_eq!(array.len(), 2);
        assert_eq!(array[0]["rank"], 1);
        assert_eq!(array[1]["rank"], 2);
        assert_eq!(array[0]["title"], "First");
        assert_eq!(array[0]["authors"].as_array().unwrap().len(), 22);
        let text: &str = array[0]["text"].as_str().unwrap();
        assert!(text.ends_with("word..."), "{text}");
        assert!(text.chars().count() <= 303);
        assert_eq!(array[1]["text"], "Short text.");
    }

    #[test]
    fn json_object_has_exactly_the_contract_fields() {
        let value = parse(&format_json(&[hit("T", "x")], false));
        let object = value[0].as_object().unwrap();
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "authors", "folder", "paper", "position", "rank", "score", "section", "text",
                "title", "year"
            ]
        );
        assert_eq!(object["paper"], "/lib/speech_2021/paper.md");
        assert_eq!(object["folder"], "/lib/speech_2021");
        assert_eq!(object["year"], 2021);
        assert_eq!(object["position"], 12);
        assert_eq!(object["score"], 0.0325);
        assert_eq!(object["section"], "Evaluation metrics");
    }

    #[test]
    fn json_missing_year_is_null() {
        let mut undated = hit("T", "x");
        undated.year = None;
        let value = parse(&format_json(&[undated], false));
        assert!(value[0]["year"].is_null());
    }

    #[test]
    fn json_full_text_keeps_newlines_and_length() {
        let stored: String = "line one\n\nline  two ".repeat(100);
        let value = parse(&format_json(&[hit("T", &stored)], true));
        assert_eq!(value[0]["text"].as_str().unwrap(), stored);
    }

    #[test]
    fn empty_hits_json_array() {
        assert_eq!(format_json(&[], false), "[]");
        assert_eq!(format_json(&[], true), "[]");
    }
}
