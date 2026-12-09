//! Pure decisions: which papers are new, changed, unchanged or gone, and whether the
//! stored papers belong to the library given.

use std::path::Path;

use crate::db::StoredPaper;
use crate::error::AppError;

/// A paper found on disk whose fingerprint could be computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprinted {
    pub folder: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub new: Vec<String>,
    pub changed: Vec<String>,
    pub unchanged: Vec<String>,
    pub removed: Vec<String>,
}

/// `walked` holds every folder found on disk, also those that failed to fingerprint:
/// a broken `paper.md` must not delete the paper's old indexed version.
pub fn make_plan(
    stored: &[StoredPaper],
    walked: &[String],
    fingerprinted: &[Fingerprinted],
) -> Plan {
    let mut plan = Plan::default();
    for found in fingerprinted {
        let stored_paper = stored.iter().find(|paper| paper.folder == found.folder);
        match stored_paper {
            None => plan.new.push(found.folder.clone()),
            Some(paper) if paper.content_sha256 == found.fingerprint => {
                plan.unchanged.push(found.folder.clone());
            }
            Some(_) => plan.changed.push(found.folder.clone()),
        }
    }
    plan.removed = stored
        .iter()
        .filter(|paper| !walked.contains(&paper.folder))
        .map(|paper| paper.folder.clone())
        .collect();
    plan
}

/// A collection holds one library: papers stored under another parent folder mean the
/// wrong library path was given, and indexing would delete them all.
pub fn check_library_matches(
    collection: &str,
    stored: &[StoredPaper],
    library: &Path,
) -> Result<(), AppError> {
    let foreign = stored
        .iter()
        .find(|paper| Path::new(&paper.folder).parent() != Some(library));
    match foreign {
        None => Ok(()),
        Some(paper) => Err(AppError::LibraryMismatch {
            collection: collection.to_string(),
            stored: Path::new(&paper.folder)
                .parent()
                .unwrap_or(Path::new(""))
                .to_path_buf(),
            given: library.to_path_buf(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn stored(folder: &str, hash: &str) -> StoredPaper {
        StoredPaper {
            folder: folder.to_string(),
            content_sha256: hash.to_string(),
        }
    }

    fn found(folder: &str, hash: &str) -> Fingerprinted {
        Fingerprinted {
            folder: folder.to_string(),
            fingerprint: hash.to_string(),
        }
    }

    fn names(folders: &[&str]) -> Vec<String> {
        folders.iter().map(|folder| folder.to_string()).collect()
    }

    #[test]
    fn sorts_papers_into_new_changed_unchanged_and_removed() {
        let stored_papers = [stored("a", "h1"), stored("b", "h2"), stored("gone", "h3")];
        let fingerprinted = [found("a", "h1"), found("b", "h9"), found("new", "h4")];
        let walked: Vec<String> = names(&["a", "b", "new"]);
        let plan: Plan = make_plan(&stored_papers, &walked, &fingerprinted);
        assert_eq!(plan.unchanged, names(&["a"]));
        assert_eq!(plan.changed, names(&["b"]));
        assert_eq!(plan.new, names(&["new"]));
        assert_eq!(plan.removed, names(&["gone"]));
    }

    #[test]
    fn a_walked_paper_that_failed_to_fingerprint_is_not_removed() {
        let stored_papers = [stored("broken", "h1")];
        let plan: Plan = make_plan(&stored_papers, &names(&["broken"]), &[]);
        assert_eq!(plan, Plan::default());
    }

    #[test]
    fn matching_parent_passes_and_empty_collection_passes() {
        let library = PathBuf::from("/lib/thesis");
        let papers = [stored("/lib/thesis/a", "h"), stored("/lib/thesis/b", "h")];
        assert!(check_library_matches("thesis", &papers, &library).is_ok());
        assert!(check_library_matches("thesis", &[], &library).is_ok());
    }

    #[test]
    fn other_parent_names_both_paths() {
        let library = PathBuf::from("/lib/research");
        let papers = [stored("/lib/thesis/a", "h")];
        let error: AppError = check_library_matches("thesis", &papers, &library).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Collection 'thesis' holds papers from /lib/thesis; you gave /lib/research. \
             Use a new collection."
        );
    }

    #[test]
    fn a_nested_stored_folder_is_a_mismatch() {
        let library = PathBuf::from("/lib");
        let papers = [stored("/lib/x/a", "h")];
        assert!(check_library_matches("c", &papers, &library).is_err());
    }
}
