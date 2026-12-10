//! Runs `scripts/install.sh` against temp dirs only, never the real `~/.local/bin` or
//! `~/.claude`. Ignored: the script does a release build, which takes minutes.
//! Run with `cargo test --test install -- --ignored`.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SKILL_NAME: &str = "academia-search";

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(test_name: &str) -> Sandbox {
        let root: PathBuf =
            std::env::temp_dir().join(format!("acsrch-install-{}-{test_name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create sandbox");
        Sandbox { root }
    }

    fn bin_dir(&self) -> PathBuf {
        self.root.join("bin")
    }

    fn skills_dir(&self) -> PathBuf {
        self.root.join("skills")
    }

    fn run_installer(&self) -> Output {
        self.run_installer_with(self.bin_dir().as_os_str(), self.skills_dir().as_os_str())
    }

    fn run_installer_with(&self, bin_arg: &OsStr, skills_arg: &OsStr) -> Output {
        self.installer_command(bin_arg, skills_arg)
            .output()
            .expect("run install.sh")
    }

    fn installer_command(&self, bin_arg: &OsStr, skills_arg: &OsStr) -> Command {
        let mut command: Command = Command::new(repo_root().join("scripts/install.sh"));
        command
            .arg("--bin-dir")
            .arg(bin_arg)
            .arg("--skills-dir")
            .arg(skills_arg);
        command
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_installed(sandbox: &Sandbox) {
    let binary: PathBuf = sandbox.bin_dir().join("academia_search");
    let mode: u32 = fs::metadata(&binary)
        .expect("binary exists")
        .permissions()
        .mode();
    assert_ne!(mode & 0o111, 0, "binary is not executable");

    let link: PathBuf = sandbox.skills_dir().join(SKILL_NAME);
    let target: PathBuf = fs::read_link(&link).expect("skill path is a symlink");
    assert_eq!(target, repo_root().join("skills").join(SKILL_NAME));
}

fn run_copied_binary_with_bad_collection(sandbox: &Sandbox) {
    let output: Output = Command::new(sandbox.bin_dir().join("academia_search"))
        .args(["search", "x", "--collection", "Bad Name"])
        .output()
        .expect("run installed binary");
    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    assert!(stderr_of(&output).contains("[a-z][a-z0-9_]{0,63}"));
}

#[test]
#[ignore = "release build takes minutes"]
fn installs_binary_and_links_skill_twice() {
    let sandbox: Sandbox = Sandbox::new("twice");

    let first: Output = sandbox.run_installer();
    assert_eq!(first.status.code(), Some(0), "{}", stderr_of(&first));
    assert_installed(&sandbox);
    run_copied_binary_with_bad_collection(&sandbox);
    // The temp bin dir is not on PATH, so AC8's warning must show.
    assert!(
        stderr_of(&first).contains("not on PATH"),
        "{}",
        stderr_of(&first)
    );

    let second: Output = sandbox.run_installer();
    assert_eq!(second.status.code(), Some(0), "{}", stderr_of(&second));
    assert_installed(&sandbox);
}

#[test]
#[ignore = "release build takes minutes"]
fn refuses_real_folder_at_skill_path() {
    let sandbox: Sandbox = Sandbox::new("refuse");
    let real_folder: PathBuf = sandbox.skills_dir().join(SKILL_NAME);
    fs::create_dir_all(&real_folder).expect("create real folder");
    let marker: PathBuf = real_folder.join("keep.txt");
    fs::write(&marker, "mine").expect("write marker");

    let output: Output = sandbox.run_installer();

    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    assert!(stderr_of(&output).contains(real_folder.to_str().expect("utf8 path")));
    assert!(is_real_folder(&real_folder), "folder was replaced");
    assert_eq!(fs::read_to_string(&marker).expect("marker kept"), "mine");
}

fn is_real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

#[test]
#[ignore = "release build takes minutes"]
fn refuses_foreign_symlink_at_skill_path() {
    let sandbox: Sandbox = Sandbox::new("foreign");
    let elsewhere: PathBuf = sandbox.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("create target");
    fs::create_dir_all(sandbox.skills_dir()).expect("create skills dir");
    let link: PathBuf = sandbox.skills_dir().join(SKILL_NAME);
    symlink(&elsewhere, &link).expect("create foreign link");

    let output: Output = sandbox.run_installer();

    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    let stderr: String = stderr_of(&output);
    assert!(
        stderr.contains(link.to_str().expect("utf8 path")),
        "{stderr}"
    );
    assert!(
        stderr.contains(elsewhere.to_str().expect("utf8 path")),
        "{stderr}"
    );
    assert_eq!(fs::read_link(&link).expect("still a link"), elsewhere);
}

#[test]
#[ignore = "release build takes minutes"]
fn replaces_dangling_symlink_at_skill_path() {
    let sandbox: Sandbox = Sandbox::new("dangling");
    fs::create_dir_all(sandbox.skills_dir()).expect("create skills dir");
    let link: PathBuf = sandbox.skills_dir().join(SKILL_NAME);
    symlink(sandbox.root.join("gone"), &link).expect("create dangling link");

    let output: Output = sandbox.run_installer();

    assert_eq!(output.status.code(), Some(0), "{}", stderr_of(&output));
    assert_installed(&sandbox);
}

#[test]
#[ignore = "release build takes minutes"]
fn bin_dir_on_path_with_trailing_slash_gives_no_warning() {
    let sandbox: Sandbox = Sandbox::new("slash");
    let path: String = format!(
        "{}:{}",
        sandbox.bin_dir().display(),
        std::env::var("PATH").expect("PATH set")
    );
    let bin_with_slash: String = format!("{}/", sandbox.bin_dir().display());

    let output: Output = sandbox
        .installer_command(
            OsStr::new(&bin_with_slash),
            sandbox.skills_dir().as_os_str(),
        )
        .env("PATH", path)
        .output()
        .expect("run install.sh");

    assert_eq!(output.status.code(), Some(0), "{}", stderr_of(&output));
    assert!(
        !stderr_of(&output).contains("not on PATH"),
        "{}",
        stderr_of(&output)
    );
}

#[test]
#[ignore = "release build takes minutes"]
fn leading_tilde_expands_to_home() {
    let sandbox: Sandbox = Sandbox::new("tilde");
    let real_home: String = std::env::var("HOME").expect("HOME set");
    // cargo and rustup find their homes through HOME, so pin them before faking it.
    let output: Output = sandbox
        .installer_command(OsStr::new("~/bin"), OsStr::new("~/skills"))
        .env("HOME", &sandbox.root)
        .env("CARGO_HOME", format!("{real_home}/.cargo"))
        .env("RUSTUP_HOME", format!("{real_home}/.rustup"))
        .output()
        .expect("run install.sh");

    assert_eq!(output.status.code(), Some(0), "{}", stderr_of(&output));
    assert_installed(&sandbox);
}

#[test]
fn unset_home_fails_with_a_clear_message() {
    let sandbox: Sandbox = Sandbox::new("nohome");

    // Fails before any build, so this one is not ignored.
    let output: Output = Command::new(repo_root().join("scripts/install.sh"))
        .env_remove("HOME")
        .output()
        .expect("run install.sh");

    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    assert!(
        stderr_of(&output).contains("HOME is not set"),
        "{}",
        stderr_of(&output)
    );
    drop(sandbox);
}
