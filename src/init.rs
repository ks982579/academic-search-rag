//! The `init` command: validate, load credentials, connect, create the schema.

use std::path::Path;

use crate::collection::CollectionName;
use crate::config::{CredentialSource, Credentials, load_credentials};
use crate::db::{CONNECT_TIMEOUT, Database};
use crate::error::AppError;
use crate::schema::ensure_collection_schema;

pub async fn run_init(
    raw_collection: &str,
    endpoint: &str,
    read_env: impl Fn(&str) -> Option<String>,
    env_file_path: &Path,
) -> Result<CollectionName, AppError> {
    // Validate first: a bad name must fail before any connection attempt.
    let collection: CollectionName = CollectionName::parse(raw_collection)?;
    let (credentials, source): (Credentials, CredentialSource) =
        load_credentials(read_env, env_file_path)?;
    let database: Database =
        Database::connect(endpoint, &credentials, &source, CONNECT_TIMEOUT).await?;
    ensure_collection_schema(&database, &collection).await?;
    Ok(collection)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_server::TestServer;
    use std::path::PathBuf;

    fn env_of(user: &'static str, pass: &'static str) -> impl Fn(&str) -> Option<String> {
        move |name: &str| match name {
            "SURREAL_USER" => Some(user.to_string()),
            "SURREAL_PASS" => Some(pass.to_string()),
            _ => None,
        }
    }

    fn no_file() -> PathBuf {
        PathBuf::from("/nonexistent/acsrch/.env")
    }

    #[tokio::test]
    async fn invalid_name_is_rejected_before_connecting() {
        let dead_endpoint: String = TestServer::unused_endpoint();
        let result = run_init(
            "Thesis Papers",
            &dead_endpoint,
            env_of("t", "t"),
            &no_file(),
        )
        .await;
        assert!(matches!(
            result,
            Err(AppError::InvalidCollectionName { .. })
        ));
    }

    #[tokio::test]
    async fn init_twice_on_spawned_server_succeeds() {
        let server = TestServer::start("t", "t");
        for _ in 0..2 {
            let name = run_init("thesis", &server.endpoint(), env_of("t", "t"), &no_file())
                .await
                .unwrap();
            assert_eq!(name.as_str(), "thesis");
        }
    }

    #[tokio::test]
    async fn init_with_wrong_password_names_the_source_not_the_password() {
        let server = TestServer::start("t", "t");
        let result = run_init(
            "thesis",
            &server.endpoint(),
            env_of("t", "nope"),
            &no_file(),
        )
        .await;
        let message: String = result.unwrap_err().to_string();
        assert!(message.contains("SURREAL_USER"), "{message}");
        assert!(!message.contains("nope"), "{message}");
    }
}
