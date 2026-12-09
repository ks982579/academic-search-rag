//! Test only: a throwaway library of paper folders.

use std::fs;
use std::path::{Path, PathBuf};

use crate::citation::test_folder::TestFolder;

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
