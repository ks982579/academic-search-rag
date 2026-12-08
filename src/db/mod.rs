//! The only module that imports `surrealdb`. Speaks `AppError` and plain strings.

#[cfg(test)]
pub mod test_server;

use surrealdb::Surreal;
use surrealdb::engine::any::{self, Any};
use surrealdb::opt::auth::Root;
use surrealdb::types::NotAllowedError;

use crate::config::{CredentialSource, Credentials};
use crate::error::AppError;

/// Matches the bind address in `scripts/start-db.sh`.
pub const ENDPOINT: &str = "ws://127.0.0.1:8420";

pub struct Database {
    client: Surreal<Any>,
}

impl Database {
    pub async fn connect(
        endpoint: &str,
        credentials: &Credentials,
        credential_source: &CredentialSource,
    ) -> Result<Self, AppError> {
        let translate = |error: surrealdb::Error| -> AppError {
            translate_connect_error(&error, endpoint, credential_source)
        };
        let client: Surreal<Any> = any::connect(endpoint).await.map_err(translate)?;
        let root = Root {
            username: credentials.username.clone(),
            password: credentials.password.clone(),
        };
        client.signin(root).await.map_err(translate)?;
        Ok(Self { client })
    }

    /// Runs a multi-statement script; any failed statement is an error.
    pub async fn run_script(&self, script: &str) -> Result<(), AppError> {
        // Without `check()` a failed statement is silently ignored.
        let response = self
            .client
            .query(script)
            .await
            .map_err(translate_query_error)?;
        response.check().map_err(translate_query_error)?;
        Ok(())
    }

    /// `mem://` has no root user, so this skips sign-in.
    #[cfg(test)]
    pub async fn open_in_memory() -> Self {
        let client: Surreal<Any> = any::connect("mem://")
            .await
            .expect("open in-memory database");
        Self { client }
    }

    /// Debug text of the last statement's result, for assertions.
    #[cfg(test)]
    pub async fn query_text(&self, script: &str) -> Result<String, AppError> {
        let mut response = self
            .client
            .query(script)
            .await
            .map_err(translate_query_error)?
            .check()
            .map_err(translate_query_error)?;
        let last_statement: usize = response.num_statements() - 1;
        let value: surrealdb::types::Value = response
            .take(last_statement)
            .map_err(translate_query_error)?;
        Ok(format!("{value:?}"))
    }
}

fn translate_connect_error(
    error: &surrealdb::Error,
    endpoint: &str,
    credential_source: &CredentialSource,
) -> AppError {
    if error.is_connection() {
        AppError::DatabaseUnreachable {
            endpoint: endpoint.to_string(),
        }
    } else if matches!(error.not_allowed_details(), Some(NotAllowedError::Auth(_))) {
        AppError::CredentialsRejected {
            credential_source: credential_source.clone(),
        }
    } else {
        translate_query_error(error.clone())
    }
}

fn translate_query_error(error: surrealdb::Error) -> AppError {
    AppError::DatabaseQuery {
        message: error.message().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::test_server::TestServer;
    use super::*;

    fn credentials(username: &str, password: &str) -> Credentials {
        Credentials {
            username: username.to_string(),
            password: password.to_string(),
        }
    }

    #[tokio::test]
    async fn connect_to_dead_port_reports_unreachable() {
        let endpoint: String = TestServer::unused_endpoint();
        let result = Database::connect(
            &endpoint,
            &credentials("t", "t"),
            &CredentialSource::ProcessEnvironment,
        )
        .await;
        let error: AppError = result.err().expect("dead port must fail");
        assert_eq!(error, AppError::DatabaseUnreachable { endpoint });
        assert!(error.to_string().contains("scripts/start-db.sh"));
    }

    #[tokio::test]
    async fn connect_with_wrong_password_reports_rejected() {
        let server = TestServer::start("t", "t");
        let source = CredentialSource::ProcessEnvironment;
        let result =
            Database::connect(&server.endpoint(), &credentials("t", "wrongpw"), &source).await;
        let error: AppError = result.err().expect("wrong password must fail");
        assert_eq!(
            error,
            AppError::CredentialsRejected {
                credential_source: source
            }
        );
        assert!(!error.to_string().contains("wrongpw"));
    }

    #[tokio::test]
    async fn connect_with_right_password_runs_scripts() {
        let server = TestServer::start("t", "t");
        let source = CredentialSource::ProcessEnvironment;
        let database = Database::connect(&server.endpoint(), &credentials("t", "t"), &source)
            .await
            .unwrap();
        database.run_script("RETURN 1;").await.unwrap();
        let error = database.run_script("THROW 'boom';").await.unwrap_err();
        assert!(matches!(error, AppError::DatabaseQuery { .. }), "{error}");
    }
}
