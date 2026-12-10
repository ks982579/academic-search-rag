//! Test only: hits for the output tests.

use crate::db::SearchHit;

pub fn hit(title: &str, text: &str) -> SearchHit {
    SearchHit {
        title: title.to_string(),
        authors: vec!["Smith, J.".to_string(), "Lee, K.".to_string()],
        year: Some(2021),
        section: "Evaluation metrics".to_string(),
        folder: "/lib/speech_2021".to_string(),
        text: text.to_string(),
        position: 12,
        score: 0.0325,
    }
}
