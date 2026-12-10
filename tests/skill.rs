//! Ties `skills/academia-search/SKILL.md` to the CLI. Collection is forced to an invalid
//! name so the binary fails before connecting and never reaches port 8420.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const SEARCH_COMMAND_PREFIX: &str = "academia_search search";
const INVALID_COLLECTION: &str = "Bad Name";
const FIXED_LIMIT: &str = "5";

fn skill_text() -> String {
    let path: PathBuf =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skills/academia-search/SKILL.md");
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn frontmatter_value(text: &str, key: &str) -> Option<String> {
    let body: &str = text.strip_prefix("---\n")?.split("\n---").next()?;
    let prefix: String = format!("{key}:");
    body.lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .map(|value| value.trim().to_string())
}

fn search_command_lines(text: &str) -> Vec<String> {
    let mut inside_fence: bool = false;
    let mut commands: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            inside_fence = !inside_fence;
        } else if inside_fence && line.starts_with(SEARCH_COMMAND_PREFIX) {
            commands.push(line.to_string());
        }
    }
    commands
}

/// Splits on spaces, keeping single-quoted text whole (no escapes: the skill's commands use none).
fn split_args(line: &str) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut current: String = String::new();
    let mut in_quotes: bool = false;
    for character in line.chars() {
        match character {
            '\'' => in_quotes = !in_quotes,
            ' ' if !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

fn runnable_args(line: &str) -> Vec<String> {
    let mut args: Vec<String> = split_args(line).into_iter().skip(1).collect();
    let mut index: usize = 0;
    while index < args.len() {
        if args[index] == "--collection" && index + 1 < args.len() {
            args[index + 1] = INVALID_COLLECTION.to_string();
        } else if args[index] == "<n>" {
            args[index] = FIXED_LIMIT.to_string();
        }
        index += 1;
    }
    args
}

#[test]
fn frontmatter_names_skill_and_allows_search() {
    let text: String = skill_text();
    assert_eq!(
        frontmatter_value(&text, "name").as_deref(),
        Some("academia-search")
    );
    let description: String = frontmatter_value(&text, "description").unwrap_or_default();
    assert!(!description.is_empty(), "description is empty");
    let allowed: String = frontmatter_value(&text, "allowed-tools").unwrap_or_default();
    assert!(
        allowed.contains("Bash(academia_search search *)"),
        "{allowed}"
    );
    assert!(allowed.contains("Bash(rg *)"), "{allowed}");
}

#[test]
fn every_search_command_in_skill_is_accepted_by_cli() {
    let commands: Vec<String> = search_command_lines(&skill_text());
    assert!(!commands.is_empty(), "no search command found in SKILL.md");
    for command in commands {
        let output: Output = Command::new(env!("CARGO_BIN_EXE_academia_search"))
            .args(runnable_args(&command))
            .output()
            .expect("run academia_search");
        let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(1), "{command}: {stderr}");
        assert!(
            stderr.contains("[a-z][a-z0-9_]{0,63}"),
            "{command}: {stderr}"
        );
    }
}
