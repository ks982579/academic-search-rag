//! Command-line parsing. The only module that imports `clap`.

use clap::{Parser, Subcommand};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Init { collection: String },
}

/// Exits with clap's usage message (code 2) on bad arguments.
pub fn parse_command() -> Command {
    Command::from(Cli::parse())
}

impl From<Cli> for Command {
    fn from(cli: Cli) -> Self {
        match cli.command {
            CliCommand::Init { collection } => Command::Init { collection },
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
