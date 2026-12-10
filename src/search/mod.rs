//! The `search` command: embed the question, run the hybrid query, return the hits.
//!
//! Flow: validate, connect, check the collection, embed the question, query. It never
//! writes: no schema work, no inserts.

use std::path::Path;

use crate::collection::CollectionName;
use crate::config::{CredentialSource, Credentials, load_credentials};
use crate::db::{CONNECT_TIMEOUT, Database, SearchHit};
use crate::embed::Embedder;
use crate::endpoints::Endpoints;
use crate::error::AppError;

mod json;
mod preview;
#[cfg(test)]
mod sample;
#[cfg(test)]
mod tests;
mod text;

/// The most and fewest passages one search returns; `cli` enforces the same range.
pub const MIN_LIMIT: usize = 1;
pub const MAX_LIMIT: usize = 100;

/// Each side of the hybrid query offers this many candidates per hit wanted, so rrf has
/// rows to merge from both lists.
const CANDIDATES_PER_HIT: usize = 5;

pub async fn run_search(
    question: &str,
    raw_collection: &str,
    limit: usize,
    endpoints: &Endpoints<'_>,
    read_env: impl Fn(&str) -> Option<String>,
    env_file_path: &Path,
) -> Result<Vec<SearchHit>, AppError> {
    // Cheapest checks first: bad input must fail before any connection or embedding.
    let collection: CollectionName = CollectionName::parse(raw_collection)?;
    if question.trim().is_empty() {
        return Err(AppError::EmptyQuestion);
    }
    if !(MIN_LIMIT..=MAX_LIMIT).contains(&limit) {
        return Err(AppError::InvalidLimit { limit });
    }
    let (credentials, source): (Credentials, CredentialSource) =
        load_credentials(read_env, env_file_path)?;
    let database: Database =
        Database::connect(endpoints.database, &credentials, &source, CONNECT_TIMEOUT).await?;
    if !database.collection_exists(&collection).await? {
        return Err(AppError::CollectionMissing {
            name: collection.as_str().to_string(),
        });
    }
    database.use_collection(&collection).await?;
    let query_vector: Vec<f32> = Embedder::new(endpoints.ollama)
        .embed_query(question)
        .await?;
    database
        .hybrid_search(&query_vector, question, CANDIDATES_PER_HIT * limit, limit)
        .await
}

/// How `search` prints its hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputMode {
    Text,
    /// Text cut to a preview.
    Json,
    /// Text as stored.
    JsonFullText,
}

pub fn render(hits: &[SearchHit], collection: &str, mode: OutputMode) -> String {
    match mode {
        OutputMode::Text => text::format_text(hits, collection),
        OutputMode::Json => json::format_json(hits, false),
        OutputMode::JsonFullText => json::format_json(hits, true),
    }
}
