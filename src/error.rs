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
}
