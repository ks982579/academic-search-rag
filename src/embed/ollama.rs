//! The only module that imports `reqwest`. Sends one `/api/embed` request and turns every
//! outcome into project types. Decisions (batching, prefixes, shape checks) live elsewhere.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// What one successful round trip to Ollama produced.
#[derive(Debug, PartialEq)]
pub enum EmbedReply {
    Vectors(Vec<Vec<f32>>),
    /// Ollama refused a batch as longer than the context. Its answer does not say which
    /// input, so the caller re-sends them one at a time to find out.
    InputTooLong,
}

/// A local server accepts in milliseconds; matches `db::CONNECT_TIMEOUT`.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const MODEL_MISSING_MESSAGE: &str = "not found";
const CONTEXT_OVERFLOW_MESSAGE: &str = "exceeds the context length";
const HTTP_OK: u16 = 200;
pub const HTTP_BAD_REQUEST: u16 = 400;
const HTTP_NOT_FOUND: u16 = 404;

pub struct OllamaClient {
    http: reqwest::Client,
    endpoint: String,
    timeout: Duration,
}

#[derive(Serialize)]
struct EmbedRequest<'a> {
    model: &'a str,
    input: &'a [String],
    // false: Ollama's default cuts the tail of long input silently.
    truncate: bool,
    options: EmbedOptions,
}

#[derive(Serialize)]
struct EmbedOptions {
    num_ctx: u32,
}

#[derive(Deserialize)]
struct EmbedResponse {
    embeddings: Vec<Vec<f32>>,
}

#[derive(Deserialize)]
struct ErrorResponse {
    error: String,
}

impl OllamaClient {
    pub fn new(endpoint: &str, timeout: Duration) -> Self {
        Self::build(endpoint, timeout, CONNECT_TIMEOUT)
    }

    fn build(endpoint: &str, timeout: Duration, connect_timeout: Duration) -> Self {
        // no_proxy: HTTP_PROXY must not reroute calls to the local Ollama.
        let http: reqwest::Client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(connect_timeout)
            .build()
            .expect("reqwest client with only proxy and timeout settings builds");
        Self {
            http,
            endpoint: endpoint.to_string(),
            timeout,
        }
    }

    pub async fn embed(
        &self,
        model: &str,
        inputs: &[String],
        context_tokens: u32,
    ) -> Result<EmbedReply, AppError> {
        let request = EmbedRequest {
            model,
            input: inputs,
            truncate: false,
            options: EmbedOptions {
                num_ctx: context_tokens,
            },
        };
        let response = self
            .http
            .post(format!("{}/api/embed", self.endpoint))
            .timeout(self.timeout)
            .json(&request)
            .send()
            .await
            .map_err(|error| self.transport_error(&error))?;
        let status: u16 = response.status().as_u16();
        let body: String = response
            .text()
            .await
            .map_err(|error| self.transport_error(&error))?;
        interpret_reply(status, &body, model)
    }

    // Any transport failure that is not a timeout means the server is not usable.
    fn transport_error(&self, error: &reqwest::Error) -> AppError {
        // A connect-phase timeout is also is_timeout(); it means "down", not "slow".
        if error.is_timeout() && !error.is_connect() {
            AppError::OllamaTimeout {
                endpoint: self.endpoint.clone(),
                seconds: self.timeout.as_secs(),
            }
        } else {
            AppError::OllamaUnreachable {
                endpoint: self.endpoint.clone(),
            }
        }
    }
}

fn interpret_reply(status: u16, body: &str, model: &str) -> Result<EmbedReply, AppError> {
    let message: String = error_message(body);
    match status {
        HTTP_OK => parse_vectors(body),
        // A wrong path also answers 404, as plain text; only Ollama's JSON error names a model.
        HTTP_NOT_FOUND if is_model_missing_error(body) => Err(AppError::EmbeddingModelMissing {
            model: model.to_string(),
        }),
        HTTP_BAD_REQUEST if message.contains(CONTEXT_OVERFLOW_MESSAGE) => {
            Ok(EmbedReply::InputTooLong)
        }
        _ => Err(AppError::EmbeddingFailed { status, message }),
    }
}

fn is_model_missing_error(body: &str) -> bool {
    serde_json::from_str::<ErrorResponse>(body)
        .is_ok_and(|response| response.error.contains(MODEL_MISSING_MESSAGE))
}

fn parse_vectors(body: &str) -> Result<EmbedReply, AppError> {
    serde_json::from_str::<EmbedResponse>(body)
        .map(|response| EmbedReply::Vectors(response.embeddings))
        .map_err(|error| AppError::EmbeddingFailed {
            status: HTTP_OK,
            message: format!("unreadable reply: {error}"),
        })
}

/// Ollama's `{"error": "..."}` text, or the raw body when it is not that shape.
fn error_message(body: &str) -> String {
    serde_json::from_str::<ErrorResponse>(body)
        .map(|response| response.error)
        .unwrap_or_else(|_| body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embed::stub_server::{Canned, StubOllama, unused_endpoint};

    const MODEL: &str = "qwen3-embedding:8b";
    const CONTEXT: u32 = 8192;
    const LONG_TIMEOUT: Duration = Duration::from_secs(5);

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    async fn embed_against(stub: &StubOllama, inputs: &[&str]) -> Result<EmbedReply, AppError> {
        OllamaClient::new(&stub.endpoint, LONG_TIMEOUT)
            .embed(MODEL, &strings(inputs), CONTEXT)
            .await
    }

    #[tokio::test]
    async fn request_sends_model_truncate_and_context() {
        let stub = StubOllama::start(vec![Canned::reply(200, r#"{"embeddings":[[1.0],[2.0]]}"#)]);
        embed_against(&stub, &["alpha", "beta"]).await.unwrap();
        let sent: serde_json::Value = serde_json::from_str(&stub.request_bodies()[0]).unwrap();
        assert_eq!(
            sent,
            serde_json::json!({
                "model": "qwen3-embedding:8b",
                "input": ["alpha", "beta"],
                "truncate": false,
                "options": {"num_ctx": 8192},
            })
        );
    }

    #[tokio::test]
    async fn ok_reply_gives_vectors_in_order() {
        let stub = StubOllama::start(vec![Canned::reply(
            200,
            r#"{"model":"m","embeddings":[[1.0,0.5],[2.0,0.25],[3.0,0.125]]}"#,
        )]);
        let reply = embed_against(&stub, &["a", "b", "c"]).await.unwrap();
        assert_eq!(
            reply,
            EmbedReply::Vectors(vec![vec![1.0, 0.5], vec![2.0, 0.25], vec![3.0, 0.125]])
        );
    }

    #[tokio::test]
    async fn closed_port_is_unreachable() {
        let endpoint = unused_endpoint();
        let error = OllamaClient::new(&endpoint, LONG_TIMEOUT)
            .embed(MODEL, &strings(&["a"]), CONTEXT)
            .await
            .unwrap_err();
        assert_eq!(error, AppError::OllamaUnreachable { endpoint });
        assert!(error.to_string().contains("Start it with ollama serve."));
    }

    #[tokio::test]
    async fn missing_model_says_pull() {
        let stub = StubOllama::start(vec![Canned::reply(
            404,
            r#"{"error":"model 'qwen3-embedding:8b' not found"}"#,
        )]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingModelMissing {
                model: MODEL.to_string()
            }
        );
        assert!(error.to_string().contains("ollama pull qwen3-embedding:8b"));
    }

    #[tokio::test]
    async fn context_overflow_is_a_distinct_reply() {
        let stub = StubOllama::start(vec![Canned::reply(
            400,
            r#"{"error":"the input length exceeds the context length"}"#,
        )]);
        let reply = embed_against(&stub, &["a"]).await.unwrap();
        assert_eq!(reply, EmbedReply::InputTooLong);
    }

    #[tokio::test]
    async fn other_400_is_failed_not_too_long() {
        let stub = StubOllama::start(vec![Canned::reply(400, r#"{"error":"bad request"}"#)]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingFailed {
                status: 400,
                message: "bad request".to_string()
            }
        );
    }

    #[tokio::test]
    async fn other_status_is_failed() {
        let stub = StubOllama::start(vec![Canned::reply(500, r#"{"error":"boom"}"#)]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingFailed {
                status: 500,
                message: "boom".to_string()
            }
        );
    }

    #[tokio::test]
    async fn non_json_error_body_is_kept_as_message() {
        let stub = StubOllama::start(vec![Canned::reply(502, "bad gateway")]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingFailed {
                status: 502,
                message: "bad gateway".to_string()
            }
        );
    }

    #[tokio::test]
    async fn silent_server_times_out() {
        let stub = StubOllama::start(vec![Canned::Silent]);
        let error = OllamaClient::new(&stub.endpoint, Duration::from_millis(200))
            .embed(MODEL, &strings(&["a"]), CONTEXT)
            .await
            .unwrap_err();
        assert_eq!(
            error,
            AppError::OllamaTimeout {
                endpoint: stub.endpoint.clone(),
                seconds: 0
            }
        );
    }

    #[tokio::test]
    async fn unreadable_ok_body_is_failed() {
        let stub = StubOllama::start(vec![Canned::reply(200, "{not json")]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        let AppError::EmbeddingFailed { status, message } = error else {
            panic!("expected EmbeddingFailed, got {error:?}");
        };
        assert_eq!(status, 200);
        assert!(message.contains("unreadable reply"), "{message}");
    }

    #[tokio::test]
    async fn plain_text_404_is_failed_not_model_missing() {
        let stub = StubOllama::start(vec![Canned::reply(404, "404 page not found")]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingFailed {
                status: 404,
                message: "404 page not found".to_string()
            }
        );
    }

    #[tokio::test]
    async fn json_404_without_not_found_is_failed() {
        let stub = StubOllama::start(vec![Canned::reply(404, r#"{"error":"gone"}"#)]);
        let error = embed_against(&stub, &["a"]).await.unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingFailed {
                status: 404,
                message: "gone".to_string()
            }
        );
    }

    // Child process, so the proxy variables never touch this process's environment.
    #[test]
    fn proxy_environment_is_ignored() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "embed::ollama::tests::ok_reply_gives_vectors_in_order",
            ])
            .env("HTTP_PROXY", "http://127.0.0.1:9")
            .env("http_proxy", "http://127.0.0.1:9")
            .env("ALL_PROXY", "http://127.0.0.1:9")
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        assert!(stdout.contains("1 passed"), "{stdout}");
    }

    // Fills the listen queue so further connects hang in the handshake.
    #[tokio::test]
    async fn connect_phase_timeout_is_unreachable_not_timeout() {
        let listener: std::net::TcpListener = crate::test_ports::bind_listener();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let _queued: Vec<std::net::TcpStream> = (0..1024)
            .map_while(|_| {
                std::net::TcpStream::connect_timeout(
                    &listener.local_addr().unwrap(),
                    Duration::from_millis(50),
                )
                .ok()
            })
            .collect();
        let error = OllamaClient::build(&endpoint, LONG_TIMEOUT, Duration::from_millis(200))
            .embed(MODEL, &strings(&["a"]), CONTEXT)
            .await
            .unwrap_err();
        assert_eq!(error, AppError::OllamaUnreachable { endpoint });
    }
}
