use super::*;
use crate::collection::CollectionName;
use crate::config::{CredentialSource, Credentials};
use crate::db::test_server::TestServer;
use crate::db::{CONNECT_TIMEOUT, Database, PaperRecord, PassageRecord};
use crate::embed::stub_server::{Canned, StubOllama, unused_endpoint};
use crate::init::run_init;
use crate::schema::EMBEDDING_DIMENSIONS;
use crate::test_support::{env, no_env_file};

const TOO_LONG_BODY: &str = r#"{"error":"the input length exceeds the context length"}"#;

/// Unit vector: never zero, so cosine distance is defined. Different hot indexes are
/// orthogonal (distance 1.0).
fn one_hot(hot_index: usize) -> Vec<f32> {
    let mut vector = vec![0.0_f32; EMBEDDING_DIMENSIONS];
    vector[hot_index] = 1.0;
    vector
}

/// Close to `one_hot(0)`; a larger `step` is farther from the query.
fn near_query(step: usize) -> Vec<f32> {
    let mut vector = one_hot(0);
    vector[10 + step] = 0.01 * (step as f32 + 1.0);
    vector
}

fn query_reply(vector: &[f32]) -> Canned {
    let body = serde_json::json!({ "embeddings": [vector] }).to_string();
    Canned::reply(200, &body)
}

fn stub_answering(vector: &[f32]) -> StubOllama {
    StubOllama::start(vec![query_reply(vector)])
}

struct Fixture {
    server: TestServer,
}

impl Fixture {
    async fn with_collections(names: &[&str]) -> Self {
        let server = TestServer::start("t", "t");
        for name in names {
            run_init(name, &server.endpoint(), env(), &no_env_file())
                .await
                .unwrap();
        }
        Self { server }
    }

    async fn open(&self, collection: &str) -> Database {
        let credentials = Credentials {
            username: "t".to_string(),
            password: "t".to_string(),
        };
        let source = CredentialSource::ProcessEnvironment;
        let database = Database::connect(
            &self.server.endpoint(),
            &credentials,
            &source,
            CONNECT_TIMEOUT,
        )
        .await
        .unwrap();
        let name = CollectionName::parse(collection).unwrap();
        database.use_collection(&name).await.unwrap();
        database
    }

    /// One paper holding one passage per `(text, embedding)` pair.
    async fn add_paper(&self, collection: &str, folder: &str, passages: Vec<(&str, Vec<f32>)>) {
        let paper = PaperRecord {
            folder: folder.to_string(),
            content_sha256: "h".to_string(),
            title: format!("Title of {folder}"),
            authors: vec!["Ada Lovelace".to_string(), "Alan Turing".to_string()],
            year: Some(2021),
        };
        let records: Vec<PassageRecord> = passages
            .into_iter()
            .enumerate()
            .map(|(position, (text, embedding))| PassageRecord {
                section: "2 Method".to_string(),
                text: text.to_string(),
                position,
                embedding,
            })
            .collect();
        let database = self.open(collection).await;
        database.replace_paper(&paper, &records).await.unwrap();
    }

    async fn search(
        &self,
        question: &str,
        collection: &str,
        limit: usize,
        ollama: &str,
    ) -> Result<Vec<SearchHit>, AppError> {
        let database_endpoint: String = self.server.endpoint();
        let endpoints = Endpoints {
            database: &database_endpoint,
            ollama,
        };
        run_search(
            question,
            collection,
            limit,
            &endpoints,
            env(),
            &no_env_file(),
        )
        .await
    }

    /// Texts of the hits, in order.
    async fn texts(&self, question: &str, limit: usize, vector: &[f32]) -> Vec<String> {
        let stub = stub_answering(vector);
        let hits = self
            .search(question, "thesis", limit, &stub.endpoint)
            .await
            .unwrap();
        hits.into_iter().map(|hit| hit.text).collect()
    }

    /// Eleven passages near the query that share no word with the questions below.
    /// With limit 2 (ten candidates a side) they fill the vector side, so another
    /// passage can only be a hit through the keyword side.
    async fn add_fillers(&self) {
        let fillers: Vec<(&str, Vec<f32>)> = (0..11)
            .map(|step| ("alpha beta gamma", near_query(step)))
            .collect();
        self.add_paper("thesis", "/lib/fillers", fillers).await;
    }
}

#[tokio::test]
async fn keyword_only_passage_is_found() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    fixture.add_fillers().await;
    let far_vector = one_hot(5);
    fixture
        .add_paper("thesis", "/lib/kw", vec![("MathSpeak rules", far_vector)])
        .await;
    let texts = fixture.texts("MathSpeak", 2, &one_hot(0)).await;
    assert!(texts.contains(&"MathSpeak rules".to_string()), "{texts:?}");
}

// rrf cuts at its own limit and breaks a tie there at random, so the cut must be ours.
#[tokio::test]
async fn tie_at_the_cut_is_broken_by_folder_not_by_chance() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    let fillers: Vec<(&str, Vec<f32>)> = (0..5)
        .map(|step| ("alpha beta gamma", near_query(step)))
        .collect();
    fixture.add_paper("thesis", "/lib/z", fillers).await;
    fixture
        .add_paper("thesis", "/lib/a", vec![("cats sleep", one_hot(0))])
        .await;
    fixture
        .add_paper("thesis", "/lib/b", vec![("zebra herds", one_hot(5))])
        .await;
    // Limit 1 gives 5 candidates a side: /lib/a is rank 1 by vector only, /lib/b rank 1
    // by keyword only, so their rrf scores are equal.
    for attempt in 0..20 {
        let texts = fixture.texts("zebra", 1, &one_hot(0)).await;
        assert_eq!(texts, ["cats sleep"], "attempt {attempt}");
    }
}

#[tokio::test]
async fn vector_only_passage_is_found() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    fixture
        .add_paper(
            "thesis",
            "/lib/vec",
            vec![
                ("cats sleep all day", one_hot(0)),
                ("dogs bark", one_hot(7)),
            ],
        )
        .await;
    let texts = fixture.texts("zebra", 1, &one_hot(0)).await;
    assert_eq!(texts, ["cats sleep all day"]);
}

// Three-way contest without ties: "zebra" is on both sides and its short text gives it
// the best BM25 score; the keyword rival is pushed off the vector side by the fillers
// (limit 2 = ten candidates, eleven fillers); the vector rival shares no word.
#[tokio::test]
async fn passage_on_both_sides_ranks_first() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    fixture.add_fillers().await;
    fixture
        .add_paper(
            "thesis",
            "/lib/contest",
            vec![
                ("zebra", one_hot(0)),
                ("zebra herds roam the open plains", one_hot(5)),
                ("cats sleep all day", near_query(0)),
            ],
        )
        .await;
    let stub = stub_answering(&one_hot(0));
    let hits = fixture
        .search("zebra", "thesis", 2, &stub.endpoint)
        .await
        .unwrap();
    assert_eq!(hits[0].text, "zebra");
    let runner_up: f64 = hits[1].score;
    assert!(
        hits[0].score > runner_up,
        "{} vs {runner_up}",
        hits[0].score
    );
}

#[tokio::test]
async fn partial_word_question_matches_by_keyword() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    fixture.add_fillers().await;
    fixture
        .add_paper("thesis", "/lib/kw", vec![("zebra herds", one_hot(5))])
        .await;
    // Only "zebra" is in the passage; an AND match would return nothing.
    let texts = fixture
        .texts("what is the zebra count", 2, &one_hot(0))
        .await;
    assert!(texts.contains(&"zebra herds".to_string()), "{texts:?}");
}

#[tokio::test]
async fn returns_at_most_limit_best_first() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    let passages: Vec<(&str, Vec<f32>)> = vec![
        ("third", near_query(2)),
        ("first", near_query(0)),
        ("fifth", near_query(4)),
        ("second", near_query(1)),
        ("fourth", near_query(3)),
    ];
    fixture.add_paper("thesis", "/lib/many", passages).await;
    let texts = fixture.texts("zebra", 3, &one_hot(0)).await;
    assert_eq!(texts, ["first", "second", "third"]);
}

#[tokio::test]
async fn reads_only_the_named_collection() {
    let fixture = Fixture::with_collections(&["thesis", "other"]).await;
    fixture
        .add_paper("thesis", "/lib/a", vec![("in thesis", one_hot(0))])
        .await;
    fixture
        .add_paper("other", "/lib/b", vec![("in other", one_hot(0))])
        .await;
    let texts = fixture.texts("zebra", 10, &one_hot(0)).await;
    assert_eq!(texts, ["in thesis"]);
}

#[tokio::test]
async fn blank_question_fails_before_connecting() {
    let dead_database: String = TestServer::unused_endpoint();
    let dead_ollama: String = unused_endpoint();
    let endpoints = Endpoints {
        database: &dead_database,
        ollama: &dead_ollama,
    };
    for blank in ["", "   \n\t"] {
        let result = run_search(blank, "thesis", 10, &endpoints, env(), &no_env_file()).await;
        assert_eq!(result.unwrap_err(), AppError::EmptyQuestion);
    }
}

#[tokio::test]
async fn limit_outside_range_fails_before_connecting() {
    let dead_database: String = TestServer::unused_endpoint();
    let dead_ollama: String = unused_endpoint();
    let endpoints = Endpoints {
        database: &dead_database,
        ollama: &dead_ollama,
    };
    for limit in [0, 101] {
        let result = run_search("zebra", "thesis", limit, &endpoints, env(), &no_env_file()).await;
        assert_eq!(result.unwrap_err(), AppError::InvalidLimit { limit });
    }
}

#[tokio::test]
async fn bad_collection_name_fails_before_connecting() {
    let dead_database: String = TestServer::unused_endpoint();
    let dead_ollama: String = unused_endpoint();
    let endpoints = Endpoints {
        database: &dead_database,
        ollama: &dead_ollama,
    };
    let result = run_search("zebra", "Bad Name", 10, &endpoints, env(), &no_env_file()).await;
    assert!(matches!(
        result.unwrap_err(),
        AppError::InvalidCollectionName { .. }
    ));
}

#[tokio::test]
async fn missing_collection_is_named() {
    let fixture = Fixture::with_collections(&[]).await;
    let stub = stub_answering(&one_hot(0));
    let error = fixture
        .search("zebra", "thesis", 10, &stub.endpoint)
        .await
        .unwrap_err();
    assert_eq!(
        error,
        AppError::CollectionMissing {
            name: "thesis".to_string()
        }
    );
    assert!(stub.request_bodies().is_empty(), "Ollama must not be asked");
}

#[tokio::test]
async fn too_long_question_counts_question_chars() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    let stub = StubOllama::start(vec![Canned::reply(400, TOO_LONG_BODY)]);
    let question: String = "word ".repeat(1000);
    let error = fixture
        .search(&question, "thesis", 10, &stub.endpoint)
        .await
        .unwrap_err();
    assert_eq!(
        error,
        AppError::QuestionTooLong {
            chars: question.chars().count()
        }
    );
}

#[tokio::test]
async fn empty_collection_returns_no_hits() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    let stub = stub_answering(&one_hot(0));
    let hits = fixture
        .search("zebra", "thesis", 10, &stub.endpoint)
        .await
        .unwrap();
    assert_eq!(hits, vec![]);
}

#[tokio::test]
async fn database_down_is_unreachable() {
    let dead_database: String = TestServer::unused_endpoint();
    let stub = stub_answering(&one_hot(0));
    let endpoints = Endpoints {
        database: &dead_database,
        ollama: &stub.endpoint,
    };
    let error = run_search("zebra", "thesis", 10, &endpoints, env(), &no_env_file())
        .await
        .unwrap_err();
    assert_eq!(
        error,
        AppError::DatabaseUnreachable {
            endpoint: dead_database
        }
    );
}

#[tokio::test]
async fn ollama_down_is_unreachable() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    let dead_ollama: String = unused_endpoint();
    let error = fixture
        .search("zebra", "thesis", 10, &dead_ollama)
        .await
        .unwrap_err();
    assert!(
        matches!(error, AppError::OllamaUnreachable { .. }),
        "{error}"
    );
}

#[tokio::test]
async fn every_hit_field_is_filled() {
    let fixture = Fixture::with_collections(&["thesis"]).await;
    fixture
        .add_paper(
            "thesis",
            "/lib/full",
            vec![
                ("first", one_hot(3)),
                ("zebra line\nsecond line", one_hot(0)),
            ],
        )
        .await;
    let stub = stub_answering(&one_hot(0));
    let hits = fixture
        .search("zebra", "thesis", 1, &stub.endpoint)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    let hit: &SearchHit = &hits[0];
    assert_eq!(hit.title, "Title of /lib/full");
    assert_eq!(hit.authors, ["Ada Lovelace", "Alan Turing"]);
    assert_eq!(hit.year, Some(2021));
    assert_eq!(hit.section, "2 Method");
    assert_eq!(hit.folder, "/lib/full");
    assert_eq!(hit.text, "zebra line\nsecond line");
    assert_eq!(hit.position, 1);
    assert!(hit.score > 0.0, "{}", hit.score);
}

#[test]
fn render_picks_the_output_mode() {
    let hits = vec![super::sample::hit("T", "a\n\nb")];
    assert!(render(&hits, "thesis", OutputMode::Text).starts_with("1. T (2021)"));
    assert!(render(&hits, "thesis", OutputMode::Json).contains(r#""text":"a b""#));
    assert!(render(&hits, "thesis", OutputMode::JsonFullText).contains(r#""text":"a\n\nb""#));
}

/// Needs Ollama with the model and the thesis library. Run:
/// `ACSRCH_LIBRARY=<dir> cargo test real_library_search -- --ignored --nocapture`
/// Reads the library only: three papers that hold the word WER are copied into a
/// temp library and indexed into a throwaway `TestServer`.
#[tokio::test]
#[ignore]
async fn real_library_search() {
    use crate::index::run_index;
    use crate::index::test_library::TestLibrary;

    let Ok(library) = std::env::var("ACSRCH_LIBRARY") else {
        println!("skipped: set ACSRCH_LIBRARY to the library folder");
        return;
    };
    let copy = TestLibrary::new();
    let mut names: Vec<_> = std::fs::read_dir(&library)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut copied: usize = 0;
    for name in names {
        let Ok(markdown) = std::fs::read_to_string(format!("{library}/{name}/paper.md")) else {
            continue;
        };
        if copied < 3 && markdown.split_whitespace().any(|word| word == "WER") {
            copy.add_raw_paper(&name, &markdown);
            copied += 1;
        }
    }
    assert_eq!(copied, 3, "need three papers holding WER");
    let fixture = Fixture::with_collections(&["thesis"]).await;
    let database_endpoint: String = fixture.server.endpoint();
    let endpoints = Endpoints {
        database: &database_endpoint,
        ollama: crate::embed::ENDPOINT,
    };
    let started = std::time::Instant::now();
    run_index(
        copy.path(),
        "thesis",
        &endpoints,
        env(),
        &no_env_file(),
        &mut |line| println!("{line}"),
    )
    .await
    .unwrap();
    println!("indexed in {:?}", started.elapsed());
    let started = std::time::Instant::now();
    let hits = run_search(
        "word error rate WER",
        "thesis",
        10,
        &endpoints,
        env(),
        &no_env_file(),
    )
    .await
    .unwrap();
    println!("searched in {:?}, {} hits", started.elapsed(), hits.len());
    println!(
        "{}",
        render(&hits[..hits.len().min(2)], "thesis", OutputMode::Text)
    );
    // Case-sensitive: the acronym itself, not "wer" inside another word.
    assert!(
        hits.iter().any(|hit| hit.text.contains("WER")),
        "no WER passage"
    );
}
