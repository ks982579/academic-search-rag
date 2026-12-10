//! Runs the real binary. Only invalid names are used here: the binary connects to the
//! fixed endpoint ws://127.0.0.1:8420 and tests must never reach it.

use std::process::{Command, Output};

fn run_init_with_collection(name: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_academia_search"))
        .args(["init", "--collection", name])
        .output()
        .expect("run academia_search")
}

#[test]
fn invalid_collection_name_exits_1_and_states_the_rule() {
    for name in ["Thesis Papers", "my-papers", "1abc"] {
        let output: Output = run_init_with_collection(name);
        let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(output.status.code(), Some(1), "{name}: {stderr}");
        assert!(stderr.contains("[a-z][a-z0-9_]{0,63}"), "{name}: {stderr}");
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn index_with_invalid_collection_name_exits_1_and_states_the_rule() {
    let output: Output = Command::new(env!("CARGO_BIN_EXE_academia_search"))
        .args([
            "index",
            "/nonexistent/acsrch/library",
            "--collection",
            "Bad Name",
        ])
        .output()
        .expect("run academia_search");
    let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("[a-z][a-z0-9_]{0,63}"), "{stderr}");
}

// A missing library fails before any connection, so this never reaches port 8420.
#[test]
fn index_with_missing_library_exits_1_and_names_it() {
    let output: Output = Command::new(env!("CARGO_BIN_EXE_academia_search"))
        .args([
            "index",
            "/nonexistent/acsrch/library",
            "--collection",
            "thesis",
        ])
        .output()
        .expect("run academia_search");
    let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("/nonexistent/acsrch/library"), "{stderr}");
}

#[test]
fn index_without_collection_is_a_usage_error_with_exit_2() {
    let output: Output = Command::new(env!("CARGO_BIN_EXE_academia_search"))
        .args(["index", "/some/library"])
        .output()
        .expect("run academia_search");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn missing_collection_is_a_clap_usage_error_with_exit_2() {
    let output: Output = Command::new(env!("CARGO_BIN_EXE_academia_search"))
        .arg("init")
        .output()
        .expect("run academia_search");
    assert_eq!(output.status.code(), Some(2));
}

fn run_binary(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_academia_search"))
        .args(args)
        .output()
        .expect("run academia_search")
}

#[test]
fn search_invalid_collection_exits_1() {
    let output: Output = run_binary(&["search", "what is WER", "--collection", "Bad Name"]);
    let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("[a-z][a-z0-9_]{0,63}"), "{stderr}");
    assert!(output.stdout.is_empty());
}

#[test]
fn search_blank_question_exits_1() {
    let output: Output = run_binary(&["search", "   ", "--collection", "thesis"]);
    let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Question is empty"), "{stderr}");
}

/// Exit 2 and a usage message naming `flag`.
fn assert_usage_error_naming(output: &Output, flag: &str) {
    let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains(flag), "{flag} not in: {stderr}");
}

// Every call below that names a collection names an invalid one: if clap ever accepts
// the arguments, the run fails at name validation (exit 1) and never reaches port 8420.
#[test]
fn search_without_collection_exits_2() {
    assert_usage_error_naming(&run_binary(&["search", "what is WER"]), "--collection");
}

#[test]
fn search_limit_out_of_range_exits_2() {
    for limit in ["0", "101", "abc"] {
        let output = run_binary(&["search", "q", "--collection", "Bad Name", "--limit", limit]);
        assert_usage_error_naming(&output, "--limit");
    }
}

#[test]
fn json_and_json_full_text_conflict_exits_2() {
    let output = run_binary(&[
        "search",
        "q",
        "--collection",
        "Bad Name",
        "--json",
        "--json-full-text",
    ]);
    assert_usage_error_naming(&output, "--json-full-text");
}
