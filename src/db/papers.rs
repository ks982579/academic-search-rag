//! Paper and passage storage: the writes `index` needs, each one atomic.

use std::collections::HashMap;

use surrealdb::types::SurrealValue;

use crate::collection::CollectionName;
use crate::error::AppError;
use crate::schema::NAMESPACE;

use super::Database;
use super::root_cause::{fail_on_root_cause, should_retry};

/// What the paper table holds for a folder; enough to decide whether it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredPaper {
    pub folder: String,
    pub content_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperRecord {
    pub folder: String,
    pub content_sha256: String,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PassageRecord {
    pub section: String,
    pub text: String,
    pub position: usize,
    pub embedding: Vec<f32>,
}

/// Wire shape of a paper row. Private so no `surrealdb` type reaches the project's types.
#[derive(Clone, SurrealValue)]
struct PaperRow {
    folder: String,
    content_sha256: String,
    title: String,
    authors: Vec<String>,
    year: Option<i64>,
}

#[derive(Clone, SurrealValue)]
struct PassageRow {
    section: String,
    text: String,
    position: i64,
    embedding: Vec<f32>,
}

#[derive(SurrealValue)]
struct StoredPaperRow {
    folder: String,
    content_sha256: String,
}

#[derive(SurrealValue)]
struct NamespaceInfo {
    databases: HashMap<String, String>,
}

impl From<&PaperRecord> for PaperRow {
    fn from(paper: &PaperRecord) -> Self {
        Self {
            folder: paper.folder.clone(),
            content_sha256: paper.content_sha256.clone(),
            title: paper.title.clone(),
            authors: paper.authors.clone(),
            year: paper.year,
        }
    }
}

impl From<&PassageRecord> for PassageRow {
    fn from(passage: &PassageRecord) -> Self {
        Self {
            section: passage.section.clone(),
            text: passage.text.clone(),
            position: i64::try_from(passage.position).expect("passage position fits in i64"),
            embedding: passage.embedding.clone(),
        }
    }
}

#[cfg(test)]
impl From<PaperRow> for PaperRecord {
    fn from(row: PaperRow) -> Self {
        Self {
            folder: row.folder,
            content_sha256: row.content_sha256,
            title: row.title,
            authors: row.authors,
            year: row.year,
        }
    }
}

#[cfg(test)]
impl From<PassageRow> for PassageRecord {
    fn from(row: PassageRow) -> Self {
        Self {
            section: row.section,
            text: row.text,
            position: usize::try_from(row.position).expect("stored position is not negative"),
            embedding: row.embedding,
        }
    }
}

// Record id from the folder path: a re-index replaces the row, and a path with dots or
// slashes stays one key. The delete runs first so create cannot hit the old id.
const REPLACE_PAPER: &str = "
BEGIN TRANSACTION;
LET $id = type::record('paper', $paper.folder);
DELETE passage WHERE paper = $id;
DELETE $id;
CREATE $id CONTENT $paper;
FOR $p IN $passages {
    CREATE passage CONTENT {
        paper: $id, section: $p.section, text: $p.text,
        position: $p.position, embedding: $p.embedding
    };
};
COMMIT TRANSACTION;";

const REMOVE_PAPER: &str = "
BEGIN TRANSACTION;
LET $id = type::record('paper', $folder);
DELETE passage WHERE paper = $id;
DELETE $id;
COMMIT TRANSACTION;";

/// Runs a write, repeating it on a transaction conflict (see `should_retry`).
async fn write_with_retry<Operation, Outcome>(operation: Operation) -> Result<(), surrealdb::Error>
where
    Operation: Fn() -> Outcome,
    Outcome: Future<Output = Result<(), surrealdb::Error>>,
{
    let mut attempt: usize = 1;
    loop {
        match operation().await {
            Err(error) if should_retry(attempt, &error) => attempt += 1,
            outcome => return outcome,
        }
    }
}

impl Database {
    pub async fn use_collection(&self, collection: &CollectionName) -> Result<(), AppError> {
        // A `USE` inside an earlier `query()` does not carry over to later calls.
        self.client
            .use_ns(NAMESPACE)
            .use_db(collection.as_str())
            .await
            .map_err(self.translator())?;
        Ok(())
    }

    pub async fn collection_exists(&self, collection: &CollectionName) -> Result<bool, AppError> {
        self.client
            .use_ns(NAMESPACE)
            .await
            .map_err(self.translator())?;
        let response = self
            .client
            .query("INFO FOR NS")
            .await
            .map_err(self.translator())?;
        let mut response = fail_on_root_cause(response).map_err(self.translator())?;
        let info: Option<NamespaceInfo> = response.take(0).map_err(self.translator())?;
        let databases = info.map(|info| info.databases).unwrap_or_default();
        Ok(databases.contains_key(collection.as_str()))
    }

    pub async fn list_papers(&self) -> Result<Vec<StoredPaper>, AppError> {
        let mut response = self
            .client
            .query("SELECT folder, content_sha256 FROM paper")
            .await
            .map_err(self.translator())?;
        let rows: Vec<StoredPaperRow> = response.take(0).map_err(self.translator())?;
        Ok(rows
            .into_iter()
            .map(|row| StoredPaper {
                folder: row.folder,
                content_sha256: row.content_sha256,
            })
            .collect())
    }

    /// One transaction: a reader sees the old paper or the new one, never half.
    pub async fn replace_paper(
        &self,
        paper: &PaperRecord,
        passages: &[PassageRecord],
    ) -> Result<(), AppError> {
        let paper_row = PaperRow::from(paper);
        let passage_rows: Vec<PassageRow> = passages.iter().map(PassageRow::from).collect();
        write_with_retry(|| self.replace_paper_once(&paper_row, &passage_rows))
            .await
            .map_err(self.translator())
    }

    pub async fn remove_paper(&self, folder: &str) -> Result<(), AppError> {
        write_with_retry(|| self.remove_paper_once(folder))
            .await
            .map_err(self.translator())
    }

    async fn remove_paper_once(&self, folder: &str) -> Result<(), surrealdb::Error> {
        let response = self
            .client
            .query(REMOVE_PAPER)
            .bind(("folder", folder.to_string()))
            .await?;
        fail_on_root_cause(response)?;
        Ok(())
    }

    async fn replace_paper_once(
        &self,
        paper: &PaperRow,
        passages: &[PassageRow],
    ) -> Result<(), surrealdb::Error> {
        let response = self
            .client
            .query(REPLACE_PAPER)
            .bind(("paper", paper.clone()))
            .bind(("passages", passages.to_vec()))
            .await?;
        fail_on_root_cause(response)?;
        Ok(())
    }

    #[cfg(test)]
    async fn read_paper(&self, folder: &str) -> Option<PaperRecord> {
        let query = "SELECT folder, content_sha256, title, authors, year FROM paper \
            WHERE id = type::record('paper', $folder)";
        let mut response = self
            .client
            .query(query)
            .bind(("folder", folder.to_string()))
            .await
            .unwrap();
        let rows: Vec<PaperRow> = response.take(0).unwrap();
        rows.into_iter().next().map(PaperRecord::from)
    }

    #[cfg(test)]
    pub(crate) async fn read_passages(&self, folder: &str) -> Vec<PassageRecord> {
        let query = "SELECT section, text, position, embedding FROM passage \
            WHERE paper = type::record('paper', $folder) ORDER BY position";
        let mut response = self
            .client
            .query(query)
            .bind(("folder", folder.to_string()))
            .await
            .unwrap();
        let rows: Vec<PassageRow> = response.take(0).unwrap();
        rows.into_iter().map(PassageRecord::from).collect()
    }

    #[cfg(test)]
    async fn row_counts(&self) -> (i64, i64) {
        let mut response = self
            .client
            .query("RETURN count(SELECT * FROM paper); RETURN count(SELECT * FROM passage);")
            .await
            .unwrap();
        let papers: Option<i64> = response.take(0).unwrap();
        let passages: Option<i64> = response.take(1).unwrap();
        (papers.unwrap(), passages.unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_server::TestServer;
    use super::*;
    use crate::config::{CredentialSource, Credentials};
    use crate::schema::{EMBEDDING_DIMENSIONS, ensure_collection_schema};
    use std::time::Duration;

    const FOLDER: &str = "/lib/a.b-C_é/ü 日本";

    fn thesis() -> CollectionName {
        CollectionName::parse("thesis").unwrap()
    }

    async fn connect(server: &TestServer) -> Database {
        let credentials = Credentials {
            username: "t".to_string(),
            password: "t".to_string(),
        };
        let source = CredentialSource::ProcessEnvironment;
        Database::connect(
            &server.endpoint(),
            &credentials,
            &source,
            Duration::from_secs(5),
        )
        .await
        .unwrap()
    }

    async fn ready_database(server: &TestServer) -> Database {
        let database: Database = connect(server).await;
        ensure_collection_schema(&database, &thesis())
            .await
            .unwrap();
        database.use_collection(&thesis()).await.unwrap();
        database
    }

    fn embedding(seed: usize) -> Vec<f32> {
        // Multiples of 1/4096 are exact in f32, so a stored vector reads back equal.
        (0..EMBEDDING_DIMENSIONS)
            .map(|index| ((index + seed) % 64) as f32 / 4096.0)
            .collect()
    }

    fn paper(folder: &str, sha: &str) -> PaperRecord {
        PaperRecord {
            folder: folder.to_string(),
            content_sha256: sha.to_string(),
            title: "Verified Maths".to_string(),
            authors: vec!["Ada Lovelace".to_string(), "Alan Turing".to_string()],
            year: Some(2021),
        }
    }

    fn passage(position: usize, section: &str) -> PassageRecord {
        PassageRecord {
            section: section.to_string(),
            text: format!("passage text {position}"),
            position,
            embedding: embedding(position),
        }
    }

    #[tokio::test]
    async fn replace_paper_stores_every_field_and_reads_back_equal() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        let stored_paper: PaperRecord = paper(FOLDER, "h1");
        let stored_passages = vec![passage(3, "2 Method"), passage(4, "2 Method")];
        database
            .replace_paper(&stored_paper, &stored_passages)
            .await
            .unwrap();
        assert_eq!(database.read_paper(FOLDER).await, Some(stored_paper));
        assert_eq!(database.read_passages(FOLDER).await, stored_passages);
    }

    #[tokio::test]
    async fn replace_paper_without_year_stores_none() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        let mut undated: PaperRecord = paper(FOLDER, "h1");
        undated.year = None;
        database.replace_paper(&undated, &[]).await.unwrap();
        assert_eq!(database.read_paper(FOLDER).await, Some(undated));
    }

    #[tokio::test]
    async fn replacing_again_leaves_only_the_new_passages() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        let first = [passage(0, "1 Intro"), passage(1, "1 Intro")];
        database
            .replace_paper(&paper(FOLDER, "h1"), &first)
            .await
            .unwrap();
        let second = [passage(3, "2 Method")];
        database
            .replace_paper(&paper(FOLDER, "h2"), &second)
            .await
            .unwrap();
        assert_eq!(database.read_passages(FOLDER).await, second);
        assert_eq!(
            database.read_paper(FOLDER).await.unwrap().content_sha256,
            "h2"
        );
        assert_eq!(database.row_counts().await, (1, 1));
    }

    #[tokio::test]
    async fn failed_replace_names_the_cause_and_keeps_the_old_paper() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        let old_passages = [passage(0, "1 Intro"), passage(1, "1 Intro")];
        database
            .replace_paper(&paper(FOLDER, "h1"), &old_passages)
            .await
            .unwrap();
        let mut bad_passage: PassageRecord = passage(2, "2 Method");
        bad_passage.embedding.push(0.5);
        let error: AppError = database
            .replace_paper(&paper(FOLDER, "h2"), &[passage(0, "x"), bad_passage])
            .await
            .unwrap_err();
        let message: String = error.to_string();
        assert!(message.contains("embedding"), "{message}");
        assert!(
            !message.to_lowercase().contains("not executed"),
            "{message}"
        );
        assert_eq!(
            database.read_paper(FOLDER).await.unwrap().content_sha256,
            "h1"
        );
        assert_eq!(database.read_passages(FOLDER).await, old_passages);
    }

    #[tokio::test]
    async fn remove_paper_deletes_it_and_its_passages_only() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        database
            .replace_paper(&paper(FOLDER, "h1"), &[passage(0, "1 Intro")])
            .await
            .unwrap();
        let other: PaperRecord = paper("/lib/other", "h2");
        database
            .replace_paper(&other, &[passage(1, "1 Intro")])
            .await
            .unwrap();
        database.remove_paper(FOLDER).await.unwrap();
        assert_eq!(database.read_paper(FOLDER).await, None);
        assert_eq!(database.read_passages(FOLDER).await, vec![]);
        assert_eq!(database.read_paper("/lib/other").await, Some(other));
        assert_eq!(database.read_passages("/lib/other").await.len(), 1);
    }

    #[tokio::test]
    async fn remove_paper_that_is_not_stored_is_fine() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        database.remove_paper("/lib/never").await.unwrap();
    }

    #[tokio::test]
    async fn list_papers_returns_folder_and_fingerprint_pairs() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        database
            .replace_paper(&paper("/lib/b", "hb"), &[])
            .await
            .unwrap();
        database
            .replace_paper(&paper("/lib/a", "ha"), &[])
            .await
            .unwrap();
        let mut listed: Vec<StoredPaper> = database.list_papers().await.unwrap();
        listed.sort_by(|left, right| left.folder.cmp(&right.folder));
        let expected = vec![
            StoredPaper {
                folder: "/lib/a".to_string(),
                content_sha256: "ha".to_string(),
            },
            StoredPaper {
                folder: "/lib/b".to_string(),
                content_sha256: "hb".to_string(),
            },
        ];
        assert_eq!(listed, expected);
    }

    #[tokio::test]
    async fn collection_exists_is_false_before_init_and_true_after() {
        let server = TestServer::start("t", "t");
        let database = connect(&server).await;
        assert!(!database.collection_exists(&thesis()).await.unwrap());
        ensure_collection_schema(&database, &thesis())
            .await
            .unwrap();
        assert!(database.collection_exists(&thesis()).await.unwrap());
        let other = CollectionName::parse("other").unwrap();
        assert!(!database.collection_exists(&other).await.unwrap());
    }

    fn conflict() -> surrealdb::Error {
        surrealdb::Error::query(
            "conflict".to_string(),
            Some(surrealdb::types::QueryError::TransactionConflict),
        )
    }

    #[tokio::test]
    async fn conflicting_write_is_attempted_three_times_then_fails() {
        let attempts = std::cell::Cell::new(0_usize);
        let result = write_with_retry(|| {
            attempts.set(attempts.get() + 1);
            async { Err(conflict()) }
        })
        .await;
        assert!(result.is_err());
        assert_eq!(attempts.get(), 3);
    }

    #[tokio::test]
    async fn write_succeeds_when_a_retry_gets_through() {
        let attempts = std::cell::Cell::new(0_usize);
        let result = write_with_retry(|| {
            attempts.set(attempts.get() + 1);
            let outcome = if attempts.get() < 2 {
                Err(conflict())
            } else {
                Ok(())
            };
            async move { outcome }
        })
        .await;
        assert!(result.is_ok());
        assert_eq!(attempts.get(), 2);
    }

    #[tokio::test]
    async fn other_errors_are_not_retried() {
        let attempts = std::cell::Cell::new(0_usize);
        let result = write_with_retry(|| {
            attempts.set(attempts.get() + 1);
            async { Err(surrealdb::Error::internal("boom".to_string())) }
        })
        .await;
        assert!(result.is_err());
        assert_eq!(attempts.get(), 1);
    }

    #[tokio::test]
    async fn connection_lost_mid_run_reports_unreachable() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        let endpoint: String = server.endpoint();
        drop(server);
        let lost_paper: PaperRecord = paper(FOLDER, "h1");
        let write = database.replace_paper(&lost_paper, &[]);
        let result = tokio::time::timeout(Duration::from_secs(20), write).await;
        let error: AppError = result.expect("must fail, not hang").unwrap_err();
        assert_eq!(error, AppError::DatabaseUnreachable { endpoint });
    }

    #[tokio::test]
    async fn run_script_failing_transaction_names_the_cause() {
        let server = TestServer::start("t", "t");
        let database = ready_database(&server).await;
        let script = "BEGIN; \
            CREATE paper:a SET folder='f', content_sha256='x', title='t', authors=[]; \
            CREATE passage SET paper=paper:a, section='s', text='t', position=0, embedding=[0.1]; \
            COMMIT;";
        let message: String = database.run_script(script).await.unwrap_err().to_string();
        assert!(message.contains("embedding"), "{message}");
        assert!(
            !message.to_lowercase().contains("not executed"),
            "{message}"
        );
    }
}
