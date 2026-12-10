//! The only module that imports `surrealdb`. Speaks `AppError` and plain strings.

mod papers;
mod root_cause;
mod search;
#[cfg(test)]
pub mod test_server;

pub use papers::{PaperRecord, PassageRecord, StoredPaper};
pub use search::SearchHit;

use std::time::Duration;

use surrealdb::Surreal;
use surrealdb::engine::any::{self, Any};
use surrealdb::opt::auth::Root;
use surrealdb::types::NotAllowedError;

use crate::config::{CredentialSource, Credentials};
use crate::error::AppError;

use root_cause::fail_on_root_cause;

/// Matches the bind address in `scripts/start-db.sh`.
pub const ENDPOINT: &str = "ws://127.0.0.1:8420";

/// Local server answers in milliseconds; the SDK itself waits 25 s or more on a silent port.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Database {
    client: Surreal<Any>,
    endpoint: String,
}

impl Database {
    fn translator(&self) -> impl Fn(surrealdb::Error) -> AppError + '_ {
        |error| translate_query_error(error, &self.endpoint)
    }

    pub async fn connect(
        endpoint: &str,
        credentials: &Credentials,
        credential_source: &CredentialSource,
        timeout: Duration,
    ) -> Result<Self, AppError> {
        let attempt = Self::connect_and_sign_in(endpoint, credentials, credential_source);
        tokio::time::timeout(timeout, attempt)
            .await
            .unwrap_or_else(|_elapsed| {
                Err(AppError::DatabaseUnreachable {
                    endpoint: endpoint.to_string(),
                })
            })
    }

    async fn connect_and_sign_in(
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
        Ok(Self {
            client,
            endpoint: endpoint.to_string(),
        })
    }

    /// Runs a multi-statement script; any failed statement is an error.
    pub async fn run_script(&self, script: &str) -> Result<(), AppError> {
        // Without a check a failed statement is silently ignored.
        let response = self.client.query(script).await.map_err(self.translator())?;
        fail_on_root_cause(response).map_err(self.translator())?;
        Ok(())
    }

    /// `mem://` has no root user, so this skips sign-in.
    #[cfg(test)]
    pub async fn open_in_memory() -> Self {
        let client: Surreal<Any> = any::connect("mem://")
            .await
            .expect("open in-memory database");
        Self {
            client,
            endpoint: "mem://".to_string(),
        }
    }

    /// Debug text of the last statement's result, for assertions.
    #[cfg(test)]
    pub async fn query_text(&self, script: &str) -> Result<String, AppError> {
        let mut response = self
            .client
            .query(script)
            .await
            .map_err(self.translator())?
            .check()
            .map_err(self.translator())?;
        let last_statement: usize = response.num_statements() - 1;
        let value: surrealdb::types::Value =
            response.take(last_statement).map_err(self.translator())?;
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
        translate_query_error(error.clone(), endpoint)
    }
}

/// A lost connection mid-run reads like an unreachable server, not a failed query.
fn translate_query_error(error: surrealdb::Error, endpoint: &str) -> AppError {
    if error.is_connection() {
        return AppError::DatabaseUnreachable {
            endpoint: endpoint.to_string(),
        };
    }
    AppError::DatabaseQuery {
        message: error.message().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::test_server::TestServer;
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    const TEST_TIMEOUT: Duration = Duration::from_secs(5);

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
            TEST_TIMEOUT,
        )
        .await;
        let error: AppError = result.err().expect("dead port must fail");
        assert_eq!(error, AppError::DatabaseUnreachable { endpoint });
        assert!(error.to_string().contains("scripts/start-db.sh"));
    }

    // A refused port fails in well under a second; the 5 s timeout must not be what ends it.
    #[tokio::test]
    async fn dead_port_fails_fast_by_refusal_not_by_timeout() {
        let endpoint: String = TestServer::unused_endpoint();
        let started = Instant::now();
        let source = CredentialSource::ProcessEnvironment;
        let _ = Database::connect(&endpoint, &credentials("t", "t"), &source, TEST_TIMEOUT).await;
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn connect_to_silent_listener_times_out_as_unreachable() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("ws://{}", listener.local_addr().unwrap());
        let source = CredentialSource::ProcessEnvironment;
        let login = credentials("t", "t");
        let attempt = Database::connect(&endpoint, &login, &source, Duration::from_millis(300));
        // Outer guard: without the timeout the SDK waits 25 s or more.
        let guarded = tokio::time::timeout(Duration::from_secs(5), attempt).await;
        let error: AppError = guarded
            .expect("connect must honour its own timeout")
            .err()
            .unwrap();
        assert_eq!(error, AppError::DatabaseUnreachable { endpoint });
    }

    #[tokio::test]
    async fn connect_with_wrong_password_reports_rejected() {
        let server = TestServer::start("t", "t");
        let source = CredentialSource::ProcessEnvironment;
        let result = Database::connect(
            &server.endpoint(),
            &credentials("t", "wrongpw"),
            &source,
            TEST_TIMEOUT,
        )
        .await;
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
        let endpoint: String = server.endpoint();
        let database = Database::connect(&endpoint, &credentials("t", "t"), &source, TEST_TIMEOUT)
            .await
            .unwrap();
        database.run_script("RETURN 1;").await.unwrap();
        let error = database.run_script("THROW 'boom';").await.unwrap_err();
        assert!(matches!(error, AppError::DatabaseQuery { .. }), "{error}");
    }
}
