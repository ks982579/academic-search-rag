//! Picks the real failure out of a response where a failed transaction marks the other
//! statements "not executed".

use std::collections::HashMap;

use surrealdb::IndexedResults;
use surrealdb::types::QueryError;

/// The lowest-numbered error that is not a knock-on of another.
pub fn pick_root_cause(errors: HashMap<usize, surrealdb::Error>) -> Option<surrealdb::Error> {
    let mut ordered: Vec<(usize, surrealdb::Error)> = errors.into_iter().collect();
    ordered.sort_by_key(|(statement_index, _)| *statement_index);
    let root_position: usize = ordered
        .iter()
        .position(|(_, error)| !is_knock_on(error))
        .unwrap_or(0);
    (root_position < ordered.len()).then(|| ordered.swap_remove(root_position).1)
}

fn is_knock_on(error: &surrealdb::Error) -> bool {
    matches!(
        error.query_details(),
        Some(QueryError::NotExecuted | QueryError::Cancelled)
    )
}

pub fn is_write_conflict(error: &surrealdb::Error) -> bool {
    matches!(error.query_details(), Some(QueryError::TransactionConflict))
}

/// A write conflict is retried until `MAX_WRITE_ATTEMPTS` attempts have been made.
pub fn should_retry(attempt: usize, error: &surrealdb::Error) -> bool {
    attempt < MAX_WRITE_ATTEMPTS && is_write_conflict(error)
}

/// Seen on `mem://`, never on `ws://`; a conflict means another write got in first.
pub const MAX_WRITE_ATTEMPTS: usize = 3;

/// Unlike `IndexedResults::check`, names the cause, not "not executed due to a failed
/// transaction".
pub fn fail_on_root_cause(
    mut response: IndexedResults,
) -> Result<IndexedResults, surrealdb::Error> {
    match pick_root_cause(response.take_errors()) {
        Some(cause) => Err(cause),
        None => Ok(response),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_error(message: &str, kind: QueryError) -> surrealdb::Error {
        surrealdb::Error::query(message.to_string(), Some(kind))
    }

    #[test]
    fn root_cause_skips_not_executed_and_cancelled() {
        let errors: HashMap<usize, surrealdb::Error> = HashMap::from([
            (1, query_error("not executed", QueryError::NotExecuted)),
            (2, query_error("cancelled", QueryError::Cancelled)),
            (
                4,
                surrealdb::Error::internal("embedding wrong length".to_string()),
            ),
            (5, surrealdb::Error::internal("later failure".to_string())),
        ]);
        let cause = pick_root_cause(errors).unwrap();
        assert_eq!(cause.message(), "embedding wrong length");
    }

    #[test]
    fn root_cause_falls_back_to_first_error_when_all_are_knock_ons() {
        let errors: HashMap<usize, surrealdb::Error> = HashMap::from([
            (3, query_error("second", QueryError::NotExecuted)),
            (1, query_error("first", QueryError::Cancelled)),
        ]);
        assert_eq!(pick_root_cause(errors).unwrap().message(), "first");
    }

    #[test]
    fn no_errors_means_no_root_cause() {
        assert!(pick_root_cause(HashMap::new()).is_none());
    }

    #[test]
    fn a_conflict_is_retried_until_the_attempt_limit() {
        let conflict = query_error("conflict", QueryError::TransactionConflict);
        assert!(should_retry(1, &conflict));
        assert!(should_retry(MAX_WRITE_ATTEMPTS - 1, &conflict));
        assert!(!should_retry(MAX_WRITE_ATTEMPTS, &conflict));
        let other = surrealdb::Error::internal("boom".to_string());
        assert!(!should_retry(1, &other));
    }

    #[test]
    fn only_transaction_conflict_is_retried() {
        let conflict = query_error("conflict", QueryError::TransactionConflict);
        assert!(is_write_conflict(&conflict));
        for other in [
            query_error("nope", QueryError::NotExecuted),
            surrealdb::Error::internal("boom".to_string()),
        ] {
            assert!(!is_write_conflict(&other), "{other:?}");
        }
    }
}
