//! Test only: a throwaway library of paper folders.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::citation::test_folder::TestFolder;

/// Restores the folder's permissions on drop so the temp directory can be removed.
pub struct AccessGuard {
    path: PathBuf,
}

impl Drop for AccessGuard {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o755));
    }
}

/// Removes all access to `path`. `None` when that has no effect (running as root).
pub fn deny_access(path: &Path) -> Option<AccessGuard> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).expect("chmod 000");
    let guard = AccessGuard {
        path: path.to_path_buf(),
    };
    if fs::read_dir(path).is_ok() {
        println!("skipped: permissions do not restrict this user (root?)");
        return None;
    }
    Some(guard)
}

pub struct TestLibrary {
    root: TestFolder,
}

impl TestLibrary {
    pub fn new() -> Self {
        Self {
            root: TestFolder::new(),
        }
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    /// A paper with a front-matter title and one `Intro` section holding `body`.
    pub fn add_paper(&self, name: &str, body: &str) {
        let markdown = format!("---\ntitle: Title of {name}\n---\n# Intro\n\n{body}\n");
        self.add_raw_paper(name, &markdown);
    }

    pub fn add_raw_paper(&self, name: &str, markdown: &str) {
        self.add_paper_file(name, "paper.md", markdown);
    }

    pub fn add_paper_file(&self, name: &str, file_name: &str, content: &str) {
        let folder: PathBuf = self.path().join(name);
        fs::create_dir_all(&folder).expect("create paper folder");
        fs::write(folder.join(file_name), content).expect("write paper file");
    }

    /// A paper folder whose name is raw bytes, which need not be UTF-8.
    pub fn add_paper_with_name_bytes(&self, name: &[u8], markdown: &str) {
        let folder: PathBuf = self.path().join(OsStr::from_bytes(name));
        fs::create_dir_all(&folder).expect("create paper folder");
        fs::write(folder.join("paper.md"), markdown).expect("write paper.md");
    }

    pub fn remove_folder(&self, name: &str) {
        fs::remove_dir_all(self.path().join(name)).expect("remove paper folder");
    }

    pub fn remove_paper_file(&self, name: &str) {
        fs::remove_file(self.path().join(name).join("paper.md")).expect("remove paper.md");
    }

    /// The folder string the index stores: canonical library path plus the name.
    pub fn canonical_folder(&self, name: &str) -> String {
        let library: PathBuf = self.path().canonicalize().expect("canonical library");
        library.join(name).to_string_lossy().into_owned()
    }

    /// Every path under the library with its modified time and size, sorted.
    pub fn snapshot(&self) -> Vec<(PathBuf, std::time::SystemTime, u64)> {
        let mut entries = Vec::new();
        collect(self.path(), &mut entries);
        entries.sort();
        entries
    }
}

fn collect(directory: &Path, entries: &mut Vec<(PathBuf, std::time::SystemTime, u64)>) {
    for entry in fs::read_dir(directory).expect("read directory").flatten() {
        let metadata = entry.metadata().expect("metadata");
        entries.push((
            entry.path(),
            metadata.modified().expect("mtime"),
            metadata.len(),
        ));
        if metadata.is_dir() {
            collect(&entry.path(), entries);
        }
    }
}
