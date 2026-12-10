//! Test only: credentials and env-file stand-ins shared by the command tests.

use std::path::PathBuf;

pub fn env() -> impl Fn(&str) -> Option<String> {
    |name: &str| match name {
        "SURREAL_USER" | "SURREAL_PASS" => Some("t".to_string()),
        _ => None,
    }
}

pub fn no_env_file() -> PathBuf {
    PathBuf::from("/nonexistent/acsrch/.env")
}
