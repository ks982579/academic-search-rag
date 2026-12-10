//! Command-line parsing. The only module that imports `clap`.

use std::path::PathBuf;

use clap::builder::RangedU64ValueParser;
use clap::{Parser, Subcommand};

use crate::search::{MAX_LIMIT, MIN_LIMIT, OutputMode};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Init {
        collection: String,
    },
    Index {
        library: PathBuf,
        collection: String,
    },
    Search {
        question: String,
        collection: String,
        limit: usize,
        output: OutputMode,
    },
}

/// Exits with clap's usage message (code 2) on bad arguments.
pub fn parse_command() -> Command {
    Command::from(Cli::parse())
}

impl From<Cli> for Command {
    fn from(cli: Cli) -> Self {
        match cli.command {
            CliCommand::Init { collection } => Command::Init { collection },
            CliCommand::Index {
                library,
                collection,
            } => Command::Index {
                library,
                collection,
            },
            CliCommand::Search {
                question,
                collection,
                limit,
                json,
                json_full_text,
            } => Command::Search {
                question,
                collection,
                limit,
                output: output_mode(json, json_full_text),
            },
        }
    }
}

fn output_mode(json: bool, json_full_text: bool) -> OutputMode {
    match (json, json_full_text) {
        (_, true) => OutputMode::JsonFullText,
        (true, false) => OutputMode::Json,
        (false, false) => OutputMode::Text,
    }
}

#[derive(Parser)]
#[command(name = "academia_search", about = "Local search over academic papers")]
struct Cli {
    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Create the collection's database and schema. Safe to run again.
    Init {
        #[arg(long)]
        collection: String,
    },
    /// Store every paper folder's passages; re-embed only changed papers.
    Index {
        /// Folder whose direct children are paper folders holding a paper.md.
        library: PathBuf,
        #[arg(long)]
        collection: String,
    },
    /// Find the best passages for a question, from meaning and from words.
    Search {
        /// The question or the words to look for.
        question: String,
        #[arg(long)]
        collection: String,
        /// How many passages to return.
        #[arg(long, default_value_t = 10, value_parser = limit_parser())]
        limit: usize,
        /// Print a JSON array; each text is cut to a short preview.
        #[arg(long, conflicts_with = "json_full_text")]
        json: bool,
        /// Print a JSON array with each passage's full text.
        #[arg(long)]
        json_full_text: bool,
    },
}

fn limit_parser() -> RangedU64ValueParser<usize> {
    RangedU64ValueParser::<usize>::new().range(MIN_LIMIT as u64..=MAX_LIMIT as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_collection_parses() {
        let command = command_from(["academia_search", "init", "--collection", "thesis"]);
        assert_eq!(
            command.unwrap(),
            Command::Init {
                collection: "thesis".into()
            }
        );
    }

    #[test]
    fn index_takes_library_then_collection() {
        let command = command_from(["academia_search", "index", "/lib", "--collection", "thesis"]);
        assert_eq!(
            command.unwrap(),
            Command::Index {
                library: "/lib".into(),
                collection: "thesis".into()
            }
        );
    }

    #[test]
    fn index_without_library_or_collection_is_a_usage_error() {
        assert!(command_from(["academia_search", "index", "/lib"]).is_err());
        assert!(command_from(["academia_search", "index", "--collection", "t"]).is_err());
    }

    #[test]
    fn init_without_collection_is_a_usage_error() {
        assert!(command_from(["academia_search", "init"]).is_err());
    }

    #[test]
    fn invalid_name_still_parses_so_the_app_error_can_explain_it() {
        let command = command_from(["academia_search", "init", "--collection", "Thesis Papers"]);
        assert_eq!(
            command.unwrap(),
            Command::Init {
                collection: "Thesis Papers".into()
            }
        );
    }

    fn search_args(extra: &[&str]) -> Result<Command, clap::Error> {
        let mut args: Vec<&str> = vec!["academia_search", "search", "how is WER measured"];
        args.extend(["--collection", "thesis"]);
        args.extend(extra);
        Cli::try_parse_from(args).map(Command::from)
    }

    fn expected_search(limit: usize, output: OutputMode) -> Command {
        Command::Search {
            question: "how is WER measured".into(),
            collection: "thesis".into(),
            limit,
            output,
        }
    }

    #[test]
    fn search_parses_question_collection_limit_json() {
        let parsed = search_args(&["--limit", "25", "--json"]).unwrap();
        assert_eq!(parsed, expected_search(25, OutputMode::Json));
        let full = search_args(&["--json-full-text"]).unwrap();
        assert_eq!(full, expected_search(10, OutputMode::JsonFullText));
    }

    #[test]
    fn limit_defaults_to_10_and_output_to_text() {
        assert_eq!(
            search_args(&[]).unwrap(),
            expected_search(10, OutputMode::Text)
        );
    }

    #[test]
    fn limit_0_and_101_are_usage_errors() {
        for limit in ["0", "101", "abc"] {
            let error = search_args(&["--limit", limit]).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
        }
        assert!(search_args(&["--limit", "100"]).is_ok());
        assert!(search_args(&["--limit", "1"]).is_ok());
    }

    #[test]
    fn json_and_json_full_text_conflict() {
        let error = search_args(&["--json", "--json-full-text"]).unwrap_err();
        assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    fn command_from<const N: usize>(args: [&str; N]) -> Result<Command, clap::Error> {
        Cli::try_parse_from(args).map(Command::from)
    }
}
