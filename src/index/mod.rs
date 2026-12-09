//! The `index` command: store every paper's passages and re-embed only changed papers.
//!
//! Flow: validate, connect, check the collection and library, fingerprint every paper
//! on disk, plan (new, changed, unchanged, removed), remove stale papers, then embed and
//! write each new or changed paper in one transaction.

mod paper;
mod plan;
mod report;
#[cfg(test)]
mod test_library;
mod walk;

pub use report::{IndexReport, summary_line};

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::chunk::{Chunks, embedding_input, split_passages};
use crate::collection::CollectionName;
use crate::config::{CredentialSource, Credentials, load_credentials};
use crate::db::{CONNECT_TIMEOUT, Database, PaperRecord, PassageRecord, StoredPaper};
use crate::embed::Embedder;
use crate::error::AppError;
use crate::schema::ensure_collection_schema;
use paper::{Inspected, PaperError, build_records, classify_embed_error, inspect_paper};
use plan::{Fingerprinted, Plan, check_library_matches, make_plan};
use report::{citation_warning_line, failure_line, indexed_line, markdown_warning_line};
use walk::{PaperFolder, find_paper_folders};

/// Where the two services listen.
pub struct Endpoints<'a> {
    pub database: &'a str,
    pub ollama: &'a str,
}

/// `emit` receives every line for stderr, so tests can capture them.
pub async fn run_index(
    library: &Path,
    raw_collection: &str,
    endpoints: &Endpoints<'_>,
    read_env: impl Fn(&str) -> Option<String>,
    env_file_path: &Path,
    emit: &mut dyn FnMut(String),
) -> Result<IndexReport, AppError> {
    // Cheapest checks first: bad input must fail before any connection or embedding.
    let collection: CollectionName = CollectionName::parse(raw_collection)?;
    let canonical_library: PathBuf = canonical_directory(library)?;
    let (credentials, source): (Credentials, CredentialSource) =
        load_credentials(read_env, env_file_path)?;
    let database: Database =
        Database::connect(endpoints.database, &credentials, &source, CONNECT_TIMEOUT).await?;
    if !database.collection_exists(&collection).await? {
        return Err(AppError::CollectionMissing {
            name: collection.as_str().to_string(),
        });
    }
    // `init` may predate a schema addition; every definition is IF NOT EXISTS.
    ensure_collection_schema(&database, &collection).await?;
    database.use_collection(&collection).await?;
    let stored: Vec<StoredPaper> = database.list_papers().await?;
    let walked: Vec<PaperFolder> = find_paper_folders(&canonical_library)?;
    if walked.is_empty() {
        return Err(AppError::NoPaperFolders {
            path: canonical_library,
        });
    }
    check_library_matches(collection.as_str(), &stored, &canonical_library)?;
    let embedder = Embedder::new(endpoints.ollama);
    index_papers(&database, &embedder, &stored, &walked, emit).await
}

/// What main prints on stdout, and the failure it exits with, if any.
#[derive(Debug, PartialEq, Eq)]
pub struct IndexOutcome {
    pub summary: String,
    pub failure: Option<AppError>,
}

/// Papers that failed make the run fail, but the summary is still shown.
pub fn outcome_of(report: &IndexReport) -> IndexOutcome {
    IndexOutcome {
        summary: summary_line(report),
        failure: (report.failed > 0).then_some(AppError::PapersFailed {
            count: report.failed,
        }),
    }
}

fn canonical_directory(path: &Path) -> Result<PathBuf, AppError> {
    let not_found = || AppError::LibraryNotFound {
        path: path.to_path_buf(),
    };
    let canonical: PathBuf = path.canonicalize().map_err(|error| match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => not_found(),
        _ => AppError::LibraryUnreadable {
            path: path.to_path_buf(),
            reason: error.to_string(),
        },
    })?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err(not_found())
    }
}

/// A paper read from disk, with the key it is stored under.
struct Candidate<'a> {
    folder: &'a PaperFolder,
    key: String,
    inspected: Inspected,
}

/// The core of `index`, after the input checks. `walked` is every paper folder to
/// consider: a test may hand in a subset.
async fn index_papers(
    database: &Database,
    embedder: &Embedder,
    stored: &[StoredPaper],
    walked: &[PaperFolder],
    emit: &mut dyn FnMut(String),
) -> Result<IndexReport, AppError> {
    let mut report = IndexReport::default();
    let candidates: Vec<Candidate> = inspect_all(walked, &mut report, emit);
    let fingerprinted: Vec<Fingerprinted> = candidates
        .iter()
        .map(|candidate| Fingerprinted {
            folder: candidate.key.clone(),
            fingerprint: candidate.inspected.fingerprint.clone(),
        })
        .collect();
    let walked_keys: Vec<String> = walked.iter().map(folder_key).collect();
    let plan: Plan = make_plan(stored, &walked_keys, &fingerprinted);
    for folder in &plan.removed {
        database.remove_paper(folder).await?;
    }
    report.removed = plan.removed.len();
    report.unchanged = plan.unchanged.len();
    for candidate in &candidates {
        let is_new: bool = plan.new.contains(&candidate.key);
        if !is_new && !plan.changed.contains(&candidate.key) {
            continue;
        }
        match index_paper(database, embedder, candidate, emit).await {
            Ok(passage_count) => {
                report.passages_stored += passage_count;
                if is_new {
                    report.new += 1;
                } else {
                    report.changed += 1;
                }
            }
            Err(PaperError::Skip(reason)) => {
                emit(failure_line(&candidate.folder.name, &reason));
                report.failed += 1;
            }
            Err(PaperError::Stop(error)) => return Err(error),
        }
    }
    Ok(report)
}

fn folder_key(folder: &PaperFolder) -> String {
    folder.path.to_string_lossy().into_owned()
}

fn inspect_all<'a>(
    walked: &'a [PaperFolder],
    report: &mut IndexReport,
    emit: &mut dyn FnMut(String),
) -> Vec<Candidate<'a>> {
    let mut candidates: Vec<Candidate> = Vec::new();
    for folder in walked {
        match inspect_paper(&folder.path) {
            Ok(inspected) => candidates.push(Candidate {
                folder,
                key: folder_key(folder),
                inspected,
            }),
            Err(reason) => {
                emit(failure_line(&folder.name, &reason));
                report.failed += 1;
            }
        }
    }
    candidates
}

/// Warnings print before the embedding, so they show even when the paper then fails.
async fn index_paper(
    database: &Database,
    embedder: &Embedder,
    candidate: &Candidate<'_>,
    emit: &mut dyn FnMut(String),
) -> Result<usize, PaperError> {
    let name: &str = &candidate.folder.name;
    let inspected: &Inspected = &candidate.inspected;
    let chunks: Chunks = split_passages(&inspected.markdown);
    for warning in &inspected.citation.warnings {
        emit(citation_warning_line(name, warning));
    }
    for warning in &chunks.warnings {
        emit(markdown_warning_line(name, warning));
    }
    let inputs: Vec<String> = chunks
        .passages
        .iter()
        .map(|passage| embedding_input(&inspected.citation.title, passage))
        .collect();
    let vectors: Vec<Vec<f32>> = embedder
        .embed_passages(&inputs)
        .await
        .map_err(|error| classify_embed_error(error, &chunks.passages))?;
    let (record, passages): (PaperRecord, Vec<PassageRecord>) =
        build_records(&candidate.key, inspected, &chunks.passages, vectors);
    database
        .replace_paper(&record, &passages)
        .await
        .map_err(PaperError::Stop)?;
    emit(indexed_line(name, passages.len()));
    Ok(passages.len())
}

#[cfg(test)]
mod tests {
    use super::test_library::{TestLibrary, deny_access};
    use super::*;
    use crate::db::test_server::TestServer;
    use crate::embed::stub_server::{Canned, StubOllama, unused_endpoint};
    use crate::init::run_init;
    use crate::schema::EMBEDDING_DIMENSIONS;
    use std::path::PathBuf;
    use std::time::Duration;

    const TOO_LONG_BODY: &str = r#"{"error":"the input length exceeds the context length"}"#;

    fn env() -> impl Fn(&str) -> Option<String> {
        |name: &str| match name {
            "SURREAL_USER" | "SURREAL_PASS" => Some("t".to_string()),
            _ => None,
        }
    }

    fn no_env_file() -> PathBuf {
        PathBuf::from("/nonexistent/acsrch/.env")
    }

    /// A reply holding `count` vectors, as Ollama's `/api/embed` answers.
    fn vectors_reply(count: usize) -> Canned {
        let vectors: Vec<Vec<f32>> = (0..count)
            .map(|_| vec![0.0; EMBEDDING_DIMENSIONS])
            .collect();
        Canned::reply(
            200,
            &serde_json::json!({ "embeddings": vectors }).to_string(),
        )
    }

    /// Every test paper has one passage, so one canned reply serves every request.
    fn stub_for_one_passage_papers() -> StubOllama {
        StubOllama::start(vec![vectors_reply(1)])
    }

    struct Setup {
        server: TestServer,
    }

    impl Setup {
        async fn initialised() -> Self {
            let server = TestServer::start("t", "t");
            run_init("thesis", &server.endpoint(), env(), &no_env_file())
                .await
                .unwrap();
            Self { server }
        }

        async fn index(
            &self,
            library: &Path,
            ollama: &str,
        ) -> (Result<IndexReport, AppError>, Vec<String>) {
            self.index_into("thesis", library, ollama).await
        }

        async fn index_into(
            &self,
            collection: &str,
            library: &Path,
            ollama: &str,
        ) -> (Result<IndexReport, AppError>, Vec<String>) {
            let database_endpoint: String = self.server.endpoint();
            let endpoints = Endpoints {
                database: &database_endpoint,
                ollama,
            };
            let mut lines: Vec<String> = Vec::new();
            let result = run_index(
                library,
                collection,
                &endpoints,
                env(),
                &no_env_file(),
                &mut |line| lines.push(line),
            )
            .await;
            (result, lines)
        }

        async fn stored(&self) -> Vec<StoredPaper> {
            let database = self.open_thesis().await;
            let mut papers = database.list_papers().await.unwrap();
            papers.sort_by(|left, right| left.folder.cmp(&right.folder));
            papers
        }

        async fn open_root(&self) -> Database {
            let credentials = Credentials {
                username: "t".to_string(),
                password: "t".to_string(),
            };
            let source = CredentialSource::ProcessEnvironment;
            Database::connect(
                &self.server.endpoint(),
                &credentials,
                &source,
                Duration::from_secs(5),
            )
            .await
            .unwrap()
        }

        async fn open_thesis(&self) -> Database {
            let credentials = Credentials {
                username: "t".to_string(),
                password: "t".to_string(),
            };
            let source = CredentialSource::ProcessEnvironment;
            let database = Database::connect(
                &self.server.endpoint(),
                &credentials,
                &source,
                Duration::from_secs(5),
            )
            .await
            .unwrap();
            let thesis = crate::collection::CollectionName::parse("thesis").unwrap();
            database.use_collection(&thesis).await.unwrap();
            database
        }

        async fn passage_texts(&self, library: &TestLibrary, name: &str) -> Vec<String> {
            let folder: String = library.canonical_folder(name);
            let passages = self.open_thesis().await.read_passages(&folder).await;
            passages.into_iter().map(|passage| passage.text).collect()
        }
    }

    fn two_paper_library() -> TestLibrary {
        let library = TestLibrary::new();
        library.add_paper("a", "Text of paper a.");
        library.add_paper("b", "Text of paper b.");
        library
    }

    #[tokio::test]
    async fn first_run_stores_each_paper_with_its_passages() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        let (result, lines) = setup.index(library.path(), &stub.endpoint).await;
        let report = result.unwrap();
        assert_eq!(
            report,
            IndexReport {
                new: 2,
                passages_stored: 2,
                ..IndexReport::default()
            }
        );
        let folders: Vec<String> = setup.stored().await.into_iter().map(|p| p.folder).collect();
        assert_eq!(
            folders,
            [library.canonical_folder("a"), library.canonical_folder("b")]
        );
        assert_eq!(
            setup.passage_texts(&library, "a").await,
            ["Text of paper a."]
        );
        assert_eq!(lines, ["indexed a (1 passages)", "indexed b (1 passages)"]);
        assert_eq!(stub.request_bodies().len(), 2);
    }

    #[tokio::test]
    async fn second_run_sends_nothing_to_ollama() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        let (result, lines) = setup.index(library.path(), &stub.endpoint).await;
        assert_eq!(
            result.unwrap(),
            IndexReport {
                unchanged: 2,
                ..IndexReport::default()
            }
        );
        assert!(lines.is_empty(), "{lines:?}");
        assert_eq!(
            stub.request_bodies().len(),
            2,
            "no request in the second run"
        );
    }

    #[tokio::test]
    async fn edited_paper_is_re_embedded_alone_and_its_old_passages_go() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        library.add_paper("b", "New words in b.");
        let (result, _) = setup.index(library.path(), &stub.endpoint).await;
        assert_eq!(
            result.unwrap(),
            IndexReport {
                changed: 1,
                unchanged: 1,
                passages_stored: 1,
                ..IndexReport::default()
            }
        );
        assert_eq!(stub.request_bodies().len(), 3);
        assert_eq!(
            setup.passage_texts(&library, "b").await,
            ["New words in b."]
        );
        assert_eq!(
            setup.passage_texts(&library, "a").await,
            ["Text of paper a."]
        );
    }

    #[tokio::test]
    async fn deleted_folder_or_deleted_paper_md_removes_the_paper() {
        let setup = Setup::initialised().await;
        let library = TestLibrary::new();
        for name in ["a", "b", "c"] {
            library.add_paper(name, "Some text.");
        }
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        library.remove_folder("b");
        library.remove_paper_file("c");
        let (result, _) = setup.index(library.path(), &stub.endpoint).await;
        assert_eq!(
            result.unwrap(),
            IndexReport {
                unchanged: 1,
                removed: 2,
                ..IndexReport::default()
            }
        );
        let folders: Vec<String> = setup.stored().await.into_iter().map(|p| p.folder).collect();
        assert_eq!(folders, [library.canonical_folder("a")]);
        assert!(setup.passage_texts(&library, "b").await.is_empty());
    }

    #[tokio::test]
    async fn the_library_is_not_written() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        library.add_paper_file("a", "citation.ris", "TY  - JOUR\nTI  - Ris Title\nER  -\n");
        let before = library.snapshot();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        assert_eq!(library.snapshot(), before);
    }

    #[tokio::test]
    async fn paper_without_title_fails_alone_and_others_are_stored() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        library.add_raw_paper("c", "# Intro\n\nNo title anywhere.\n");
        let stub = stub_for_one_passage_papers();
        let (result, lines) = setup.index(library.path(), &stub.endpoint).await;
        let report = result.unwrap();
        assert_eq!(report.failed, 1);
        assert_eq!(report.new, 2);
        assert!(
            lines.iter().any(|l| l.starts_with("c: no title found")),
            "{lines:?}"
        );
        assert_eq!(setup.stored().await.len(), 2);
    }

    #[tokio::test]
    async fn failed_paper_keeps_its_old_indexed_version() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        library.add_raw_paper("a", "# Intro\n\nNow with no title.\n");
        let (result, _) = setup.index(library.path(), &stub.endpoint).await;
        let report = result.unwrap();
        assert_eq!((report.failed, report.removed, report.unchanged), (1, 0, 1));
        assert_eq!(
            setup.passage_texts(&library, "a").await,
            ["Text of paper a."]
        );
    }

    #[tokio::test]
    async fn too_long_passage_names_folder_and_position() {
        let setup = Setup::initialised().await;
        let library = TestLibrary::new();
        library.add_paper("a", "Text of paper a.");
        let stub = StubOllama::start(vec![Canned::reply(400, TOO_LONG_BODY)]);
        let (result, lines) = setup.index(library.path(), &stub.endpoint).await;
        assert_eq!(result.unwrap().failed, 1);
        let expected_prefix = "a: passage 0 (Intro) is ";
        assert!(
            lines.iter().any(|l| l.starts_with(expected_prefix)),
            "{lines:?}"
        );
        assert!(setup.stored().await.is_empty());
    }

    #[tokio::test]
    async fn ollama_down_stops_the_run() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let dead: String = unused_endpoint();
        let (result, _) = setup.index(library.path(), &dead).await;
        assert!(
            matches!(result, Err(AppError::OllamaUnreachable { .. })),
            "{result:?}"
        );
        assert!(setup.stored().await.is_empty());
    }

    #[tokio::test]
    async fn ollama_failing_mid_run_stops_and_keeps_finished_papers() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = StubOllama::start(vec![
            vectors_reply(1),
            Canned::reply(500, r#"{"error":"boom"}"#),
        ]);
        let (result, _) = setup.index(library.path(), &stub.endpoint).await;
        assert!(
            matches!(result, Err(AppError::EmbeddingFailed { .. })),
            "{result:?}"
        );
        let folders: Vec<String> = setup.stored().await.into_iter().map(|p| p.folder).collect();
        assert_eq!(folders, [library.canonical_folder("a")]);
    }

    #[tokio::test]
    async fn warnings_print_only_for_papers_indexed_in_this_run() {
        let setup = Setup::initialised().await;
        let library = TestLibrary::new();
        library.add_paper("a", "Text.\n\n```\nnever closed");
        library.add_paper_file("a", "bad.ris", "not a ris file");
        let stub = stub_for_one_passage_papers();
        let (_, first) = setup.index(library.path(), &stub.endpoint).await;
        assert!(
            first
                .iter()
                .any(|l| l.starts_with("a/paper.md:") && l.ends_with(": unclosed ``` fence")),
            "{first:?}"
        );
        assert!(
            first.iter().any(|l| l.starts_with("a/bad.ris: ")),
            "{first:?}"
        );
        let (_, second) = setup.index(library.path(), &stub.endpoint).await;
        assert!(second.is_empty(), "{second:?}");
    }

    #[tokio::test]
    async fn paper_with_no_passages_is_stored() {
        let setup = Setup::initialised().await;
        let library = TestLibrary::new();
        library.add_raw_paper("a", "---\ntitle: Only Refs\n---\n# References\n\n1. Foo\n");
        let stub = stub_for_one_passage_papers();
        let report = setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        assert_eq!(report.new, 1);
        assert_eq!(setup.stored().await.len(), 1);
        assert!(stub.request_bodies().is_empty());
    }

    #[tokio::test]
    async fn indexed_folder_that_becomes_unreadable_fails_and_is_not_removed() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        let Some(_guard) = deny_access(&library.path().join("a")) else {
            return;
        };
        let (result, lines) = setup.index(library.path(), &stub.endpoint).await;
        let report = result.unwrap();
        assert_eq!((report.failed, report.removed, report.unchanged), (1, 0, 1));
        assert!(
            lines.iter().any(|line| line.starts_with("a: ")),
            "{lines:?}"
        );
        assert_eq!(setup.stored().await.len(), 2);
    }

    #[tokio::test]
    async fn folder_name_that_is_not_utf8_is_indexed_and_then_unchanged() {
        let setup = Setup::initialised().await;
        let library = TestLibrary::new();
        library.add_paper_with_name_bytes(b"caf\xff", "---\ntitle: T\n---\n# Intro\n\nText.\n");
        let stub = stub_for_one_passage_papers();
        let first = setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        assert_eq!((first.new, first.failed), (1, 0));
        let second = setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        assert_eq!((second.unchanged, second.removed), (1, 0));
    }

    #[tokio::test]
    async fn the_same_library_through_a_symlink_or_trailing_slash_is_the_same_library() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        let aliases = TestLibrary::new();
        let link: PathBuf = aliases.path().join("link");
        std::os::unix::fs::symlink(library.path(), &link).unwrap();
        let slashed: PathBuf = PathBuf::from(format!("{}/", library.path().display()));
        for alias in [link, slashed] {
            let (result, _) = setup.index(&alias, &stub.endpoint).await;
            let report = result.unwrap();
            assert_eq!((report.unchanged, report.removed, report.failed), (2, 0, 0));
        }
        assert_eq!(stub.request_bodies().len(), 2);
    }

    #[tokio::test]
    async fn index_adds_schema_definitions_an_older_init_lacked() {
        let server = TestServer::start("t", "t");
        let old_schema: String = crate::schema::schema_script(
            &crate::collection::CollectionName::parse("thesis").unwrap(),
        )
        .lines()
        .filter(|line| !line.contains("passage_paper"))
        .collect::<Vec<&str>>()
        .join("\n");
        let setup = Setup { server };
        setup
            .open_root()
            .await
            .run_script(&old_schema)
            .await
            .unwrap();
        let before: String = setup
            .open_thesis()
            .await
            .query_text("INFO FOR TABLE passage")
            .await
            .unwrap();
        assert!(!before.contains("passage_paper"), "{before}");
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        let after: String = setup
            .open_thesis()
            .await
            .query_text("INFO FOR TABLE passage")
            .await
            .unwrap();
        assert!(after.contains("passage_paper"), "{after}");
    }

    #[test]
    fn failed_papers_give_summary_and_a_failure_to_exit_with() {
        let report = IndexReport {
            new: 1,
            failed: 2,
            ..IndexReport::default()
        };
        let outcome: IndexOutcome = outcome_of(&report);
        assert_eq!(outcome.summary, summary_line(&report));
        assert_eq!(outcome.failure, Some(AppError::PapersFailed { count: 2 }));
    }

    #[test]
    fn a_clean_run_has_no_failure() {
        let outcome: IndexOutcome = outcome_of(&IndexReport {
            new: 3,
            ..IndexReport::default()
        });
        assert_eq!(outcome.failure, None);
    }

    #[test]
    fn library_that_cannot_be_read_is_not_reported_as_missing() {
        let parent = TestLibrary::new();
        parent.add_paper("locked", "x");
        let library: PathBuf = parent.path().join("locked/inner");
        let Some(_guard) = deny_access(&parent.path().join("locked")) else {
            return;
        };
        let error: AppError = canonical_directory(&library).unwrap_err();
        assert!(
            matches!(error, AppError::LibraryUnreadable { .. }),
            "{error}"
        );
        assert!(error.to_string().contains("denied"), "{error}");
    }

    // Bad input fails before any embedding: each case ends with 0 stub requests.

    #[tokio::test]
    async fn invalid_collection_name_fails_before_any_connection() {
        let library = two_paper_library();
        let dead: String = TestServer::unused_endpoint();
        let endpoints = Endpoints {
            database: &dead,
            ollama: &unused_endpoint(),
        };
        let result = run_index(
            library.path(),
            "Bad Name",
            &endpoints,
            env(),
            &no_env_file(),
            &mut |_| {},
        )
        .await;
        assert!(
            matches!(result, Err(AppError::InvalidCollectionName { .. })),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn missing_or_non_directory_library_fails_before_any_connection() {
        let dead: String = TestServer::unused_endpoint();
        let endpoints = Endpoints {
            database: &dead,
            ollama: &unused_endpoint(),
        };
        let library = two_paper_library();
        let file: PathBuf = library.path().join("a/paper.md");
        for bad in [PathBuf::from("/nonexistent/acsrch/lib"), file] {
            let result = run_index(
                &bad,
                "thesis",
                &endpoints,
                env(),
                &no_env_file(),
                &mut |_| {},
            )
            .await;
            assert!(
                matches!(result, Err(AppError::LibraryNotFound { .. })),
                "{result:?}"
            );
        }
    }

    #[tokio::test]
    async fn collection_that_was_never_initialised_is_refused() {
        let server = TestServer::start("t", "t");
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        let database_endpoint: String = server.endpoint();
        let endpoints = Endpoints {
            database: &database_endpoint,
            ollama: &stub.endpoint,
        };
        let result = run_index(
            library.path(),
            "thesus",
            &endpoints,
            env(),
            &no_env_file(),
            &mut |_| {},
        )
        .await;
        let error: AppError = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            "Collection 'thesus' does not exist. Run init --collection thesus first."
        );
        assert!(stub.request_bodies().is_empty());
    }

    #[tokio::test]
    async fn library_without_paper_folders_is_refused_and_removes_nothing() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        library.remove_folder("a");
        library.remove_folder("b");
        let (result, _) = setup.index(library.path(), &stub.endpoint).await;
        assert!(
            matches!(result, Err(AppError::NoPaperFolders { .. })),
            "{result:?}"
        );
        assert_eq!(setup.stored().await.len(), 2);
    }

    #[tokio::test]
    async fn library_from_another_path_is_refused_and_removes_nothing() {
        let setup = Setup::initialised().await;
        let library = two_paper_library();
        let other = TestLibrary::new();
        other.add_paper("x", "Other text.");
        let stub = stub_for_one_passage_papers();
        setup.index(library.path(), &stub.endpoint).await.0.unwrap();
        let (result, _) = setup.index(other.path(), &stub.endpoint).await;
        assert!(
            matches!(result, Err(AppError::LibraryMismatch { .. })),
            "{result:?}"
        );
        assert_eq!(setup.stored().await.len(), 2);
        assert_eq!(stub.request_bodies().len(), 2);
    }

    const LARGEST_PAPER: &str = "a_bilingual_templates_data_augmentation__machine_translation";

    /// Needs Ollama with the model and the thesis library. Run:
    /// `ACSRCH_LIBRARY=<dir> cargo test real_library_index -- --ignored --nocapture`
    /// Reads the library only; writes to a throwaway `TestServer`.
    #[tokio::test]
    #[ignore]
    async fn real_library_index() {
        let Ok(library) = std::env::var("ACSRCH_LIBRARY") else {
            println!("skipped: set ACSRCH_LIBRARY to the library folder");
            return;
        };
        let canonical: PathBuf = Path::new(&library).canonicalize().unwrap();
        let all: Vec<PaperFolder> = find_paper_folders(&canonical).unwrap();
        let subset: Vec<PaperFolder> = all
            .into_iter()
            .filter(|folder| {
                folder.name == LARGEST_PAPER
                    || folder.name.starts_with("a_")
                    || folder.name.starts_with("b")
            })
            .take(3)
            .collect();
        assert!(
            subset.iter().any(|folder| folder.name == LARGEST_PAPER),
            "largest folder missing"
        );
        let setup = Setup::initialised().await;
        let database = setup.open_thesis().await;
        let embedder = Embedder::new(crate::embed::ENDPOINT);
        for round in ["first", "second"] {
            let started = std::time::Instant::now();
            let report = index_papers(
                &database,
                &embedder,
                &database.list_papers().await.unwrap(),
                &subset,
                &mut |line| println!("{line}"),
            )
            .await
            .unwrap();
            println!("{round} run: {report:?} in {:?}", started.elapsed());
        }
        for folder in &subset {
            let key: String = folder_key(folder);
            let count: usize = database.read_passages(&key).await.len();
            println!("{}: {count} passages stored", folder.name);
        }
    }
}
