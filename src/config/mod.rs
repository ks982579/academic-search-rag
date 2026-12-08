//! Database credentials: process environment first, then the repo `.env`.

mod env_file;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::error::AppError;

pub const USER_VARIABLE: &str = "SURREAL_USER";
pub const PASSWORD_VARIABLE: &str = "SURREAL_PASS";

#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

// Hand-written so no `{:?}` of an error or log line can leak the password.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("username", &self.username)
            .field("password", &"<hidden>")
            .finish()
    }
}

/// Where the credentials came from; used in error messages instead of the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialSource {
    ProcessEnvironment,
    File(PathBuf),
}

impl std::fmt::Display for CredentialSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProcessEnvironment => {
                write!(
                    formatter,
                    "the environment variables {USER_VARIABLE} and {PASSWORD_VARIABLE}"
                )
            }
            Self::File(path) => write!(formatter, "the file {}", path.display()),
        }
    }
}

/// The repo `.env`, found through the source directory baked in at build time.
pub fn default_env_file_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(".env")
}

pub fn load_credentials(
    read_env: impl Fn(&str) -> Option<String>,
    env_file_path: &Path,
) -> Result<(Credentials, CredentialSource), AppError> {
    if let Some(credentials) = credentials_from_environment(&read_env) {
        return Ok((credentials, CredentialSource::ProcessEnvironment));
    }
    let credentials: Credentials = credentials_from_file(env_file_path)?;
    Ok((
        credentials,
        CredentialSource::File(env_file_path.to_path_buf()),
    ))
}

/// Both variables must be non-empty; a half-set environment falls back to the file.
fn credentials_from_environment(read_env: &impl Fn(&str) -> Option<String>) -> Option<Credentials> {
    let non_empty = |name: &str| read_env(name).filter(|value| !value.is_empty());
    Some(Credentials {
        username: non_empty(USER_VARIABLE)?,
        password: non_empty(PASSWORD_VARIABLE)?,
    })
}

fn credentials_from_file(path: &Path) -> Result<Credentials, AppError> {
    let contents: String =
        std::fs::read_to_string(path).map_err(|error| AppError::EnvFileUnreadable {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
    let values: HashMap<String, String> =
        env_file::parse_env_file(&contents).map_err(|error| AppError::EnvFileSyntax {
            path: path.to_path_buf(),
            line: error.line,
            reason: error.reason,
        })?;
    let required = |variable: &str| -> Result<String, AppError> {
        values
            .get(variable)
            .filter(|value| !value.is_empty())
            .cloned()
            .ok_or_else(|| AppError::CredentialMissing {
                variable: variable.to_string(),
                path: path.to_path_buf(),
            })
    };
    Ok(Credentials {
        username: required(USER_VARIABLE)?,
        password: required(PASSWORD_VARIABLE)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name: &str| map.get(name).cloned()
    }

    fn file_with(contents: &str) -> (tempdir::Dir, PathBuf) {
        let dir = tempdir::Dir::new();
        let path: PathBuf = dir.path().join(".env");
        fs::write(&path, contents).unwrap();
        (dir, path)
    }

    // Minimal self-cleaning temp dir; avoids a dev-dependency for one test helper.
    mod tempdir {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicUsize, Ordering};

        static COUNTER: AtomicUsize = AtomicUsize::new(0);

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Self {
                let unique: usize = COUNTER.fetch_add(1, Ordering::SeqCst);
                let path: PathBuf = std::env::temp_dir()
                    .join(format!("acsrch-config-{}-{unique}", std::process::id()));
                std::fs::create_dir_all(&path).unwrap();
                Dir(path)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    fn missing_path() -> PathBuf {
        PathBuf::from("/nonexistent/acsrch/.env")
    }

    #[test]
    fn credentials_prefer_process_env() {
        let env = env_of(&[("SURREAL_USER", "u"), ("SURREAL_PASS", "p")]);
        let (credentials, source) = load_credentials(env, &missing_path()).unwrap();
        assert_eq!(credentials.username, "u");
        assert_eq!(credentials.password, "p");
        assert_eq!(source, CredentialSource::ProcessEnvironment);
    }

    #[test]
    fn credentials_fall_back_to_file_when_env_has_only_one_variable() {
        let (_dir, path) = file_with("SURREAL_USER=\"fu\"\nSURREAL_PASS='fp'\n");
        let env = env_of(&[("SURREAL_USER", "u")]);
        let (credentials, source) = load_credentials(env, &path).unwrap();
        assert_eq!(credentials.username, "fu");
        assert_eq!(credentials.password, "fp");
        assert_eq!(source, CredentialSource::File(path));
    }

    #[test]
    fn credentials_fall_back_to_file_when_env_is_empty() {
        let (_dir, path) = file_with("SURREAL_USER=a\nSURREAL_PASS=b\n");
        let env = env_of(&[("SURREAL_USER", ""), ("SURREAL_PASS", "")]);
        let (credentials, _) = load_credentials(env, &path).unwrap();
        assert_eq!(credentials.username, "a");
    }

    #[test]
    fn credentials_missing_file_names_the_path() {
        let error = load_credentials(env_of(&[]), &missing_path()).unwrap_err();
        let message: String = error.to_string();
        assert!(matches!(error, AppError::EnvFileUnreadable { .. }));
        assert!(message.contains("/nonexistent/acsrch/.env"), "{message}");
        assert!(message.contains("SURREAL_USER"), "{message}");
        assert!(message.contains("SURREAL_PASS"), "{message}");
    }

    #[test]
    fn credentials_missing_key_names_file_and_variable() {
        let (_dir, path) = file_with("SURREAL_USER=a\n");
        let error = load_credentials(env_of(&[]), &path).unwrap_err();
        let message: String = error.to_string();
        assert!(message.contains("SURREAL_PASS"), "{message}");
        assert!(message.contains(path.to_str().unwrap()), "{message}");
    }

    #[test]
    fn credentials_empty_key_is_missing() {
        let (_dir, path) = file_with("SURREAL_USER=\nSURREAL_PASS=b\n");
        let error = load_credentials(env_of(&[]), &path).unwrap_err();
        assert!(error.to_string().contains("SURREAL_USER"));
    }

    #[test]
    fn credentials_bad_syntax_reports_line_and_never_the_value() {
        let (_dir, path) = file_with("SURREAL_USER=a\nSURREAL_PASS=sec ret\n");
        let error = load_credentials(env_of(&[]), &path).unwrap_err();
        let message: String = error.to_string();
        assert!(matches!(error, AppError::EnvFileSyntax { line: 2, .. }));
        assert!(message.contains("single quotes"), "{message}");
        assert!(!message.contains("sec ret"), "{message}");
    }

    #[test]
    fn credential_source_display_names_the_variables_or_the_file() {
        let from_file = CredentialSource::File(PathBuf::from("/some/dir/.env"));
        assert!(from_file.to_string().contains("/some/dir/.env"));
        let from_env: String = CredentialSource::ProcessEnvironment.to_string();
        assert!(from_env.contains("SURREAL_USER") && from_env.contains("SURREAL_PASS"));
    }

    #[test]
    fn debug_output_hides_the_password() {
        let credentials = Credentials {
            username: "u".into(),
            password: "hunter2".into(),
        };
        assert!(!format!("{credentials:?}").contains("hunter2"));
    }

    #[test]
    fn default_path_is_env_in_the_source_directory() {
        let path: PathBuf = default_env_file_path();
        assert!(path.ends_with(".env"));
        assert!(path.starts_with(env!("CARGO_MANIFEST_DIR")));
    }
}
