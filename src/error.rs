//! The project's error type. No message may contain the database password.

use std::path::PathBuf;

use thiserror::Error;

use crate::config::CredentialSource;

#[derive(Debug, PartialEq, Eq, Error)]
pub enum AppError {
    #[error(
        "Invalid collection name '{name}'. Use a lowercase letter, then lowercase letters, \
         digits or underscores, 64 characters at most: [a-z][a-z0-9_]{{0,63}}."
    )]
    InvalidCollectionName { name: String },

    #[error(
        "Cannot read credentials file {}: {reason}. Create this file, or set SURREAL_USER \
         and SURREAL_PASS in the environment.",
        path.display()
    )]
    EnvFileUnreadable { path: PathBuf, reason: String },

    #[error("{}:{line}: {reason}", path.display())]
    EnvFileSyntax {
        path: PathBuf,
        line: usize,
        reason: String,
    },

    #[error("{variable} is missing or empty in {}.", path.display())]
    CredentialMissing { variable: String, path: PathBuf },

    #[error("Cannot reach SurrealDB at {endpoint}. Start it with scripts/start-db.sh.")]
    DatabaseUnreachable { endpoint: String },

    #[error("SurrealDB rejected the credentials from {credential_source}.")]
    CredentialsRejected { credential_source: CredentialSource },

    #[error("SurrealDB query failed: {message}")]
    DatabaseQuery { message: String },

    #[error("Cannot reach Ollama at {endpoint}. Start it with ollama serve.")]
    OllamaUnreachable { endpoint: String },

    #[error("Ollama at {endpoint} did not answer within {seconds} s.")]
    OllamaTimeout { endpoint: String, seconds: u64 },

    #[error("Ollama has no model {model}. Pull it with ollama pull {model}.")]
    EmbeddingModelMissing { model: String },

    #[error(
        "Input {index} is {chars} characters, more than the embedding model can read. \
         It was not truncated."
    )]
    EmbeddingInputTooLong { index: usize, chars: usize },

    #[error("Question is {chars} characters, more than the embedding model can read.")]
    QuestionTooLong { chars: usize },

    #[error(
        "Limit {limit} is not allowed. Use a number from {min} to {max}.",
        min = crate::search::MIN_LIMIT,
        max = crate::search::MAX_LIMIT
    )]
    InvalidLimit { limit: usize },

    #[error("Question is empty. Give the words to search for.")]
    EmptyQuestion,

    #[error("Ollama embedding failed with status {status}: {message}")]
    EmbeddingFailed { status: u16, message: String },

    #[error("Library folder {} does not exist or is not a directory.", path.display())]
    LibraryNotFound { path: PathBuf },

    #[error("Cannot read library folder {}: {reason}", path.display())]
    LibraryUnreadable { path: PathBuf, reason: String },

    #[error(
        "No paper folders in {}. A paper folder is a direct child holding a paper.md; \
         nothing was changed.",
        path.display()
    )]
    NoPaperFolders { path: PathBuf },

    #[error("Collection '{name}' does not exist. Run init --collection {name} first.")]
    CollectionMissing { name: String },

    #[error(
        "Collection '{collection}' holds papers from {}; you gave {}. Use a new collection.",
        stored.display(),
        given.display()
    )]
    LibraryMismatch {
        collection: String,
        stored: PathBuf,
        given: PathBuf,
    },

    #[error("{count} paper(s) could not be indexed; see the lines above.")]
    PapersFailed { count: usize },

    #[error("Ollama returned {got} {what}, expected {expected}.")]
    EmbeddingShape {
        what: &'static str,
        expected: usize,
        got: usize,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_long_input_names_index_and_length() {
        let message = AppError::EmbeddingInputTooLong {
            index: 2,
            chars: 4321,
        }
        .to_string();
        assert!(message.contains("Input 2 is 4321 characters"), "{message}");
        assert!(message.contains("not truncated"), "{message}");
    }

    #[test]
    fn timeout_names_endpoint_and_seconds() {
        let message = AppError::OllamaTimeout {
            endpoint: "http://127.0.0.1:11434".to_string(),
            seconds: 120,
        }
        .to_string();
        assert_eq!(
            message,
            "Ollama at http://127.0.0.1:11434 did not answer within 120 s."
        );
    }
}
