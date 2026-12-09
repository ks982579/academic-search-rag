//! Command-line parsing. The only module that imports `clap`.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Init {
        collection: String,
    },
    Index {
        library: PathBuf,
        collection: String,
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
        }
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

    fn command_from<const N: usize>(args: [&str; N]) -> Result<Command, clap::Error> {
        Cli::try_parse_from(args).map(Command::from)
    }
}
