//! The collection schema: tables, fields and indexes created by `init`.

use crate::collection::CollectionName;
use crate::db::Database;
use crate::error::AppError;

pub const NAMESPACE: &str = "academia_search";
/// Output size of `qwen3-embedding:8b`; shared with the embedding step (ACSRCH-00004).
pub const EMBEDDING_DIMENSIONS: usize = 4096;

const SCRIPT_TEMPLATE: &str = include_str!("schema.surql");

/// Backticked because names like `null` or `select` are SurrealQL keywords; the name
/// rule forbids backticks, so the quoting cannot be escaped.
/// The collection name is interpolated because `DEFINE DATABASE` takes no bind
/// parameter; `CollectionName` is the validated type that makes that safe.
pub fn schema_script(collection: &CollectionName) -> String {
    SCRIPT_TEMPLATE
        .replace("{namespace}", NAMESPACE)
        .replace("{collection}", collection.as_str())
        .replace("{dimensions}", &EMBEDDING_DIMENSIONS.to_string())
}

pub async fn ensure_collection_schema(
    database: &Database,
    collection: &CollectionName,
) -> Result<(), AppError> {
    database.run_script(&schema_script(collection)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thesis() -> CollectionName {
        CollectionName::parse("thesis").unwrap()
    }

    #[test]
    fn script_uses_collection_namespace_and_dimensions() {
        let script: String = schema_script(&thesis());
        assert!(script.contains("DEFINE DATABASE IF NOT EXISTS `thesis`;"));
        assert!(script.contains("USE NS academia_search DB `thesis`;"));
        assert!(script.contains("HNSW DIMENSION 4096 DIST COSINE"));
        assert!(!script.contains('{'), "unreplaced placeholder");
    }

    async fn passage_info(database: &Database) -> String {
        let script = "USE NS academia_search DB `thesis`; INFO FOR TABLE passage;";
        database.query_text(script).await.unwrap()
    }

    #[tokio::test]
    async fn schema_creates_passage_indexes() {
        let database: Database = Database::open_in_memory().await;
        ensure_collection_schema(&database, &thesis())
            .await
            .unwrap();
        let info: String = passage_info(&database).await;
        assert!(info.contains("passage_text_bm25"), "{info}");
        assert!(info.contains("passage_embedding_hnsw"), "{info}");
        assert!(info.contains("passage_paper"), "{info}");
        assert!(info.contains("array<float, 4096>"), "{info}");
        for stored_definition in ["FULLTEXT", "BM25", "HNSW", "DIST COSINE"] {
            assert!(
                info.contains(stored_definition),
                "{stored_definition}: {info}"
            );
        }
    }

    #[tokio::test]
    async fn schema_accepts_collection_names_that_are_surrealql_keywords() {
        for name in ["null", "select", "none", "true", "if", "define", "info"] {
            let database: Database = Database::open_in_memory().await;
            let collection = CollectionName::parse(name).unwrap();
            ensure_collection_schema(&database, &collection)
                .await
                .expect(name);
            let script = format!("USE NS academia_search DB `{name}`; INFO FOR TABLE passage;");
            let info: String = database.query_text(&script).await.expect(name);
            assert!(info.contains("passage_embedding_hnsw"), "{name}: {info}");
        }
    }

    #[tokio::test]
    async fn schema_runs_twice() {
        let database: Database = Database::open_in_memory().await;
        ensure_collection_schema(&database, &thesis())
            .await
            .unwrap();
        let first: String = passage_info(&database).await;
        ensure_collection_schema(&database, &thesis())
            .await
            .unwrap();
        assert_eq!(passage_info(&database).await, first);
    }

    #[tokio::test]
    async fn schema_rejects_wrong_length_embedding() {
        let database: Database = Database::open_in_memory().await;
        ensure_collection_schema(&database, &thesis())
            .await
            .unwrap();
        let script = "USE NS academia_search DB `thesis`; \
            CREATE paper:a SET folder='f', content_sha256='x', title='t', authors=[]; \
            CREATE passage SET paper=paper:a, section='s', text='t', position=0, embedding=[0.1, 0.2];";
        let error: AppError = database.run_script(script).await.unwrap_err();
        assert!(error.to_string().contains("array<float,4096>"), "{error}");
    }
}
