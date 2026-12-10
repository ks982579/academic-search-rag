//! The human-readable listing. Every decoration is ASCII; paper data prints as stored.

use super::preview::preview;
use crate::db::SearchHit;

/// Authors listed before "et al."; the full list is in the JSON.
const AUTHORS_SHOWN: usize = 3;

pub fn format_text(hits: &[SearchHit], collection: &str) -> String {
    if hits.is_empty() {
        return format!("No passages found in collection '{collection}'.");
    }
    let blocks: Vec<String> = hits
        .iter()
        .enumerate()
        .map(|(index, hit)| format_hit(index + 1, hit))
        .collect();
    blocks.join("\n\n")
}

fn format_hit(rank: usize, hit: &SearchHit) -> String {
    let year: String = hit
        .year
        .map_or_else(|| "n.d.".to_string(), |year| year.to_string());
    let mut lines: Vec<String> = vec![format!("{rank}. {} ({year})", hit.title)];
    if !hit.authors.is_empty() {
        lines.push(format!("   {}", authors_line(&hit.authors)));
    }
    if !hit.section.is_empty() {
        lines.push(format!("   Section: {}", hit.section));
    }
    lines.push(format!("   {}/paper.md", hit.folder));
    lines.push(format!("   {}", preview(&hit.text)));
    lines.join("\n")
}

fn authors_line(authors: &[String]) -> String {
    let shown: String = authors
        .iter()
        .take(AUTHORS_SHOWN)
        .cloned()
        .collect::<Vec<String>>()
        .join("; ");
    if authors.len() > AUTHORS_SHOWN {
        format!("{shown} et al.")
    } else {
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::super::sample::hit;
    use super::*;

    #[test]
    fn text_lists_hits_with_preview() {
        let hits = vec![
            hit("Speech recognition", "WER is\ncomputed  here."),
            hit("Second paper", "Other text."),
        ];
        let expected = "\
1. Speech recognition (2021)
   Smith, J.; Lee, K.
   Section: Evaluation metrics
   /lib/speech_2021/paper.md
   WER is computed here.

2. Second paper (2021)
   Smith, J.; Lee, K.
   Section: Evaluation metrics
   /lib/speech_2021/paper.md
   Other text.";
        assert_eq!(format_text(&hits, "thesis"), expected);
    }

    #[test]
    fn text_collapses_whitespace_and_cuts_long_text() {
        let long: String = "word\n".repeat(200);
        let output: String = format_text(&[hit("T", &long)], "thesis");
        let last: &str = output.lines().last().unwrap();
        assert!(last.trim_start().ends_with("word..."), "{last}");
        assert!(!last.contains('\n'));
        assert!(last.trim_start().chars().count() <= 303);
    }

    #[test]
    fn authors_past_three_become_et_al() {
        let mut many = hit("T", "x");
        many.authors = ["A", "B", "C", "D", "E"].map(String::from).to_vec();
        let output: String = format_text(&[many], "thesis");
        assert!(output.contains("\n   A; B; C et al.\n"), "{output}");
        let mut three = hit("T", "x");
        three.authors = ["A", "B", "C"].map(String::from).to_vec();
        assert!(format_text(&[three], "thesis").contains("\n   A; B; C\n"));
    }

    #[test]
    fn missing_year_prints_nd() {
        let mut undated = hit("T", "x");
        undated.year = None;
        assert!(format_text(&[undated], "thesis").starts_with("1. T (n.d.)\n"));
    }

    #[test]
    fn empty_section_line_is_left_out() {
        let mut bare = hit("T", "x");
        bare.section = String::new();
        let output: String = format_text(&[bare], "thesis");
        assert!(!output.contains("Section:"), "{output}");
    }

    #[test]
    fn empty_hits_text_line() {
        assert_eq!(
            format_text(&[], "thesis"),
            "No passages found in collection 'thesis'."
        );
    }

    #[test]
    fn decorations_are_ascii() {
        let mut long = hit("T", &"word ".repeat(200));
        long.title = "plain".to_string();
        let output: String = format_text(&[long], "thesis");
        assert!(output.is_ascii(), "{output}");
    }
}
