//! Turns text into vectors with Ollama. HTTP lives in `ollama`, the only module that
//! imports `reqwest`. Decisions live here: query prefix, batching, shape checks.

pub mod ollama;
#[cfg(test)]
pub mod stub_server;

use std::time::Duration;

use crate::error::AppError;
use crate::schema::EMBEDDING_DIMENSIONS;
use ollama::{EmbedReply, HTTP_BAD_REQUEST, OllamaClient};

pub const ENDPOINT: &str = "http://127.0.0.1:11434";
pub const MODEL: &str = "qwen3-embedding:8b";
/// 16 measured at 0.7 s per warm batch of 1,500-char passages.
pub const BATCH_SIZE: usize = 16;
/// Twice Ollama's default 4096: the densest real 4,000-char passage costs 3,015 tokens.
pub const CONTEXT_TOKENS: u32 = 8192;
/// A cold model load takes about 10 s.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
pub const QUERY_TASK: &str = "Given a researcher's question about academic papers, retrieve passages that answer the question";

pub struct Embedder {
    client: OllamaClient,
    model: String,
}

impl Embedder {
    pub fn new(endpoint: &str) -> Self {
        Self {
            client: OllamaClient::new(endpoint, REQUEST_TIMEOUT),
            model: MODEL.to_string(),
        }
    }

    /// For the real-Ollama test of a missing model only.
    #[cfg(test)]
    fn with_model(mut self, model: &str) -> Self {
        self.model = model.to_string();
        self
    }

    /// Vectors in input order. Passages go to the model unchanged.
    pub async fn embed_passages(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, AppError> {
        let mut vectors: Vec<Vec<f32>> = Vec::with_capacity(inputs.len());
        for (batch_number, batch) in inputs.chunks(BATCH_SIZE).enumerate() {
            let first_index: usize = batch_number * BATCH_SIZE;
            vectors.extend(self.embed_batch(batch, first_index).await?);
        }
        Ok(vectors)
    }

    pub async fn embed_query(&self, question: &str) -> Result<Vec<f32>, AppError> {
        let prefixed: String = format!("Instruct: {QUERY_TASK}\nQuery:{question}");
        let mut vectors: Vec<Vec<f32>> = self
            .embed_passages(&[prefixed])
            .await
            .map_err(|error| count_question_only(error, question))?;
        Ok(vectors.remove(0))
    }

    async fn embed_batch(
        &self,
        batch: &[String],
        first_index: usize,
    ) -> Result<Vec<Vec<f32>>, AppError> {
        match self.send(batch).await? {
            EmbedReply::Vectors(vectors) => check_shape(vectors, batch.len()),
            EmbedReply::InputTooLong => Err(self.find_too_long_input(batch, first_index).await?),
        }
    }

    async fn send(&self, inputs: &[String]) -> Result<EmbedReply, AppError> {
        self.client.embed(&self.model, inputs, CONTEXT_TOKENS).await
    }

    // Ollama's 400 does not name the input, so re-send one at a time to find it.
    async fn find_too_long_input(
        &self,
        batch: &[String],
        first_index: usize,
    ) -> Result<AppError, AppError> {
        for (offset, input) in batch.iter().enumerate() {
            let known_too_long: bool = batch.len() == 1;
            if known_too_long
                || self.send(std::slice::from_ref(input)).await? == EmbedReply::InputTooLong
            {
                return Ok(AppError::EmbeddingInputTooLong {
                    index: first_index + offset,
                    chars: input.chars().count(),
                });
            }
        }
        Ok(AppError::EmbeddingFailed {
            status: HTTP_BAD_REQUEST,
            message: "batch exceeded the context length but no single input did".to_string(),
        })
    }
}

/// The model read the instruction prefix too; the user only typed the question.
fn count_question_only(error: AppError, question: &str) -> AppError {
    match error {
        AppError::EmbeddingInputTooLong { .. } => AppError::QuestionTooLong {
            chars: question.chars().count(),
        },
        other => other,
    }
}

fn check_shape(vectors: Vec<Vec<f32>>, expected_count: usize) -> Result<Vec<Vec<f32>>, AppError> {
    if vectors.len() != expected_count {
        return Err(AppError::EmbeddingShape {
            what: "vectors",
            expected: expected_count,
            got: vectors.len(),
        });
    }
    if let Some(wrong) = vectors.iter().find(|v| v.len() != EMBEDDING_DIMENSIONS) {
        return Err(AppError::EmbeddingShape {
            what: "dimensions",
            expected: EMBEDDING_DIMENSIONS,
            got: wrong.len(),
        });
    }
    Ok(vectors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stub_server::{Canned, StubOllama};

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// Body with `count` vectors of `dimensions` values; vector k starts with k + 1.
    fn vectors_body(count: usize, dimensions: usize) -> String {
        let vectors: Vec<Vec<f32>> = (0..count)
            .map(|k| {
                let mut vector = vec![0.0_f32; dimensions];
                if let Some(first) = vector.first_mut() {
                    *first = (k + 1) as f32;
                }
                vector
            })
            .collect();
        serde_json::json!({ "embeddings": vectors }).to_string()
    }

    fn ok(count: usize) -> Canned {
        Canned::reply(200, &vectors_body(count, EMBEDDING_DIMENSIONS))
    }

    fn sent_inputs(stub: &StubOllama) -> Vec<Vec<String>> {
        stub.request_bodies()
            .iter()
            .map(|body| {
                let json: serde_json::Value = serde_json::from_str(body).unwrap();
                serde_json::from_value(json["input"].clone()).unwrap()
            })
            .collect()
    }

    #[tokio::test]
    async fn passages_return_vectors_in_order() {
        let stub = StubOllama::start(vec![ok(3)]);
        let vectors = Embedder::new(&stub.endpoint)
            .embed_passages(&strings(&["a", "b", "c"]))
            .await
            .unwrap();
        let firsts: Vec<f32> = vectors.iter().map(|v| v[0]).collect();
        assert_eq!(firsts, vec![1.0, 2.0, 3.0]);
        assert!(vectors.iter().all(|v| v.len() == EMBEDDING_DIMENSIONS));
    }

    #[tokio::test]
    async fn splits_into_batches() {
        let stub = StubOllama::start(vec![ok(BATCH_SIZE), ok(1)]);
        let inputs: Vec<String> = (0..=BATCH_SIZE).map(|n| format!("p{n}")).collect();
        let vectors = Embedder::new(&stub.endpoint)
            .embed_passages(&inputs)
            .await
            .unwrap();
        let sizes: Vec<usize> = sent_inputs(&stub).iter().map(Vec::len).collect();
        assert_eq!(sizes, vec![16, 1]);
        assert_eq!(vectors.len(), 17);
        assert_eq!((vectors[15][0], vectors[16][0]), (16.0, 1.0));
        assert_eq!(sent_inputs(&stub)[1], strings(&["p16"]));
    }

    #[tokio::test]
    async fn query_gets_instruction_prefix() {
        let stub = StubOllama::start(vec![ok(1)]);
        let vector = Embedder::new(&stub.endpoint)
            .embed_query("what is MathSpeak")
            .await
            .unwrap();
        assert_eq!(vector.len(), EMBEDDING_DIMENSIONS);
        let expected = format!("Instruct: {QUERY_TASK}\nQuery:what is MathSpeak");
        assert_eq!(sent_inputs(&stub), vec![vec![expected]]);
    }

    #[tokio::test]
    async fn passages_sent_unchanged() {
        let stub = StubOllama::start(vec![ok(2)]);
        let inputs = strings(&["Title\n\nSection\n\ntext $x$", "  second  "]);
        Embedder::new(&stub.endpoint)
            .embed_passages(&inputs)
            .await
            .unwrap();
        assert_eq!(sent_inputs(&stub), vec![inputs]);
    }

    #[tokio::test]
    async fn over_length_names_input() {
        let long = "x".repeat(4321);
        let mut inputs: Vec<String> = (0..BATCH_SIZE + 2).map(|n| format!("p{n}")).collect();
        inputs[BATCH_SIZE + 1] = long;
        let too_long = r#"{"error":"the input length exceeds the context length"}"#;
        let stub = StubOllama::start(vec![
            ok(BATCH_SIZE),
            Canned::reply(400, too_long),
            ok(1),
            Canned::reply(400, too_long),
        ]);
        let error = Embedder::new(&stub.endpoint)
            .embed_passages(&inputs)
            .await
            .unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingInputTooLong {
                index: 17,
                chars: 4321
            }
        );
    }

    #[tokio::test]
    async fn too_long_batch_with_fitting_inputs_is_failed() {
        let too_long = r#"{"error":"the input length exceeds the context length"}"#;
        let stub = StubOllama::start(vec![Canned::reply(400, too_long), ok(1), ok(1)]);
        let error = Embedder::new(&stub.endpoint)
            .embed_passages(&strings(&["a", "b"]))
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            AppError::EmbeddingFailed { status: 400, .. }
        ));
    }

    #[tokio::test]
    async fn wrong_count_is_shape_error() {
        let stub = StubOllama::start(vec![Canned::reply(200, r#"{"embeddings":[]}"#)]);
        let error = Embedder::new(&stub.endpoint)
            .embed_passages(&strings(&["a", "b"]))
            .await
            .unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingShape {
                what: "vectors",
                expected: 2,
                got: 0
            }
        );
        assert_eq!(error.to_string(), "Ollama returned 0 vectors, expected 2.");
    }

    #[tokio::test]
    async fn wrong_length_is_shape_error() {
        let stub = StubOllama::start(vec![Canned::reply(200, &vectors_body(1, 3))]);
        let error = Embedder::new(&stub.endpoint)
            .embed_passages(&strings(&["a"]))
            .await
            .unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingShape {
                what: "dimensions",
                expected: 4096,
                got: 3
            }
        );
    }

    #[tokio::test]
    async fn empty_input_sends_nothing() {
        let stub = StubOllama::start(vec![ok(0)]);
        let vectors = Embedder::new(&stub.endpoint)
            .embed_passages(&[])
            .await
            .unwrap();
        assert!(vectors.is_empty());
        assert!(stub.request_bodies().is_empty());
    }

    // Needs Ollama running with the model pulled: cargo test real_ollama -- --ignored
    #[tokio::test]
    #[ignore]
    async fn real_ollama() {
        let embedder = Embedder::new(ENDPOINT);
        let passages = embedder
            .embed_passages(&strings(&["first passage", "second passage"]))
            .await
            .unwrap();
        assert_eq!(passages.len(), 2);
        assert!(passages.iter().all(|v| v.len() == EMBEDDING_DIMENSIONS));

        let query = embedder.embed_query("what is MathSpeak").await.unwrap();
        assert_eq!(query.len(), EMBEDDING_DIMENSIONS);

        let too_long = embedder.embed_passages(&["x ".repeat(30_000)]).await;
        assert!(matches!(
            too_long,
            Err(AppError::EmbeddingInputTooLong {
                index: 0,
                chars: 60_000
            })
        ));

        let missing = Embedder::new(ENDPOINT)
            .with_model("no-such-model:1")
            .embed_passages(&strings(&["a"]))
            .await;
        assert_eq!(
            missing,
            Err(AppError::EmbeddingModelMissing {
                model: "no-such-model:1".to_string()
            })
        );
    }

    #[tokio::test]
    async fn single_too_long_input_is_not_re_sent() {
        let too_long = r#"{"error":"the input length exceeds the context length"}"#;
        let stub = StubOllama::start(vec![Canned::reply(400, too_long)]);
        let error = Embedder::new(&stub.endpoint)
            .embed_passages(&strings(&["abc"]))
            .await
            .unwrap_err();
        assert_eq!(
            error,
            AppError::EmbeddingInputTooLong { index: 0, chars: 3 }
        );
        assert_eq!(stub.request_bodies().len(), 1);
    }
}
