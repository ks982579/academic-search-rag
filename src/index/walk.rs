//! Finds the paper folders of a library: direct children holding a `paper.md`.

use std::path::{Path, PathBuf};

use crate::error::AppError;

pub const PAPER_FILE_NAME: &str = "paper.md";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaperFolder {
    /// Folder name, for messages.
    pub name: String,
    /// Library path joined with the name; not canonicalised again, so a symlinked
    /// folder keeps the library as its parent.
    pub path: PathBuf,
}

/// Sorted by name. Dot folders (`.convert-staging`) and folders without a regular
/// `paper.md` are skipped.
pub fn find_paper_folders(canonical_library: &Path) -> Result<Vec<PaperFolder>, AppError> {
    let unreadable = |error: std::io::Error| AppError::LibraryUnreadable {
        path: canonical_library.to_path_buf(),
        reason: error.to_string(),
    };
    let mut folders: Vec<PaperFolder> = Vec::new();
    for entry in std::fs::read_dir(canonical_library).map_err(unreadable)? {
        let name: String = entry
            .map_err(unreadable)?
            .file_name()
            .to_string_lossy()
            .into_owned();
        let path: PathBuf = canonical_library.join(&name);
        if !name.starts_with('.') && path.join(PAPER_FILE_NAME).is_file() {
            folders.push(PaperFolder { name, path });
        }
    }
    folders.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(folders)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::citation::test_folder::TestFolder;
    use std::fs;

    fn write(root: &TestFolder, relative: &str, content: &str) {
        let path: PathBuf = root.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn only_direct_children_with_paper_md_count() {
        let library = TestFolder::new();
        write(&library, "b/paper.md", "x");
        write(&library, "a/paper.md", "x");
        write(&library, "unconverted/source.md", "x");
        write(&library, ".convert-staging/x/paper.md", "x");
        write(&library, ".hidden/paper.md", "x");
        write(&library, "c/d/paper.md", "x");
        write(&library, "notes.txt", "x");
        write(&library, "paper.md", "x");
        fs::create_dir(library.path().join("dir_named_paper/")).unwrap();
        fs::create_dir(library.path().join("dir_named_paper/paper.md")).unwrap();
        let found: Vec<PaperFolder> = find_paper_folders(library.path()).unwrap();
        let names: Vec<&str> = found.iter().map(|folder| folder.name.as_str()).collect();
        assert_eq!(names, ["a", "b"]);
        assert_eq!(found[0].path, library.path().join("a"));
    }

    #[test]
    fn unreadable_library_is_an_error() {
        let missing = PathBuf::from("/nonexistent/acsrch/library");
        let error = find_paper_folders(&missing).unwrap_err();
        assert!(
            matches!(error, AppError::LibraryUnreadable { .. }),
            "{error}"
        );
    }
}
