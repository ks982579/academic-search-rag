//! Test only: a throwaway directory holding fixture files, removed on drop.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

pub struct TestFolder {
    path: PathBuf,
}

impl TestFolder {
    pub fn new() -> Self {
        let id: usize = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let path: PathBuf =
            std::env::temp_dir().join(format!("acsrch_citation_{}_{id}", std::process::id()));
        fs::create_dir_all(&path).expect("create test folder");
        TestFolder { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn add_file(&self, name: &str, content: &[u8]) {
        fs::write(self.path.join(name), content).expect("write fixture file");
    }

    pub fn add_subfolder(&self, name: &str) {
        fs::create_dir(self.path.join(name)).expect("create subfolder");
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
