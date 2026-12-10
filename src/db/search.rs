//! The read-only hybrid query: vector (HNSW) and keyword (BM25) candidates merged by rrf.

use surrealdb::types::SurrealValue;

use super::Database;
use super::root_cause::fail_on_root_cause;
use crate::error::AppError;

/// One passage that answers a question, with the paper it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub section: String,
    pub folder: String,
    pub text: String,
    pub position: usize,
    pub score: f64,
}

/// Wire shape of a merged row. Private so no `surrealdb` type reaches the project's types.
/// The per-side `distance` and `score` are left out: a one-sided row lacks the other.
#[derive(SurrealValue)]
struct HitRow {
    title: String,
    authors: Vec<String>,
    year: Option<i64>,
    section: String,
    folder: String,
    text: String,
    position: i64,
    rrf_score: f64,
}

impl From<HitRow> for SearchHit {
    fn from(row: HitRow) -> Self {
        Self {
            title: row.title,
            authors: row.authors,
            year: row.year,
            section: row.section,
            folder: row.folder,
            text: row.text,
            position: usize::try_from(row.position).expect("stored position is not negative"),
            score: row.rrf_score,
        }
    }
}

/// rrf's constant: SurrealDB's own default.
const RRF_K: u32 = 60;
/// HNSW search breadth, relative to the candidates asked for.
const EF_PER_CANDIDATE: usize = 2;

const PASSAGE_FIELDS: &str = "id, paper.title AS title, paper.authors AS authors, \
    paper.year AS year, paper.folder AS folder, section, text, position";

/// K and EF of `<|K,EF|>` cannot be bound, so they are written into the text; the
/// question, the vector and the limit are always bound. `rrf` drops rows without `id`
/// and does not sort its inputs, hence `id` in both SELECTs and the ORDER BY.
/// `@1,OR@` makes any shared word a match; `@1@` would need every word.
fn hybrid_query(candidates: usize) -> String {
    let ef: usize = candidates * EF_PER_CANDIDATE;
    format!(
        "LET $vector_side = SELECT {PASSAGE_FIELDS}, vector::distance::knn() AS distance \
             FROM passage WHERE embedding <|{candidates},{ef}|> $vector;
         LET $keyword_side = SELECT {PASSAGE_FIELDS}, search::score(1) AS score \
             FROM passage WHERE text @1,OR@ $question \
             ORDER BY score DESC LIMIT {candidates};
         RETURN search::rrf([$vector_side, $keyword_side], $limit, {RRF_K});"
    )
}

/// Equal scores print in a stable order.
fn sort_hits(hits: &mut [SearchHit]) {
    hits.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.folder.cmp(&right.folder))
            .then_with(|| left.position.cmp(&right.position))
    });
}

impl Database {
    /// Best first, at most `limit`. `candidates` is how many rows each side contributes.
    /// The caller must have called `use_collection`.
    pub async fn hybrid_search(
        &self,
        query_vector: &[f32],
        question: &str,
        candidates: usize,
        limit: usize,
    ) -> Result<Vec<SearchHit>, AppError> {
        let limit_bound: i64 = i64::try_from(limit).expect("limit fits in i64");
        let response = self
            .client
            .query(hybrid_query(candidates))
            .bind(("vector", query_vector.to_vec()))
            .bind(("question", question.to_string()))
            .bind(("limit", limit_bound))
            .await
            .map_err(self.translator())?;
        let mut response = fail_on_root_cause(response).map_err(self.translator())?;
        // Statements 0 and 1 are the LETs; the merged rows are statement 2.
        let rows: Vec<HitRow> = response.take(2).map_err(self.translator())?;
        let mut hits: Vec<SearchHit> = rows.into_iter().map(SearchHit::from).collect();
        sort_hits(&mut hits);
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(folder: &str, position: usize, score: f64) -> SearchHit {
        SearchHit {
            title: String::new(),
            authors: vec![],
            year: None,
            section: String::new(),
            folder: folder.to_string(),
            text: String::new(),
            position,
            score,
        }
    }

    #[test]
    fn equal_scores_sort_by_folder_then_position() {
        let mut hits = vec![
            hit("/b", 0, 0.5),
            hit("/a", 2, 0.5),
            hit("/a", 1, 0.5),
            hit("/z", 9, 0.9),
        ];
        sort_hits(&mut hits);
        let order: Vec<(&str, usize)> = hits
            .iter()
            .map(|hit| (hit.folder.as_str(), hit.position))
            .collect();
        assert_eq!(order, [("/z", 9), ("/a", 1), ("/a", 2), ("/b", 0)]);
    }
}
