mod chunk;
mod citation;
mod cli;
mod collection;
mod config;
mod db;
mod embed;
mod endpoints;
mod error;
mod fingerprint;
mod index;
mod init;
mod schema;
mod search;
mod spans;
mod styling_html;
#[cfg(test)]
mod test_support;

use std::path::Path;
use std::process::ExitCode;

use cli::Command;

const RUNTIME_ERROR_EXIT_CODE: u8 = 1;

#[tokio::main]
async fn main() -> ExitCode {
    match run(cli::parse_command()).await {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(RUNTIME_ERROR_EXIT_CODE)
        }
    }
}

async fn run(command: Command) -> Result<String, error::AppError> {
    match command {
        Command::Index {
            library,
            collection,
        } => run_index_command(&library, &collection).await,
        Command::Search {
            question,
            collection,
            limit,
            output,
        } => run_search_command(&question, &collection, limit, output).await,
        Command::Init { collection } => {
            let read_env = |name: &str| std::env::var(name).ok();
            let env_file_path = config::default_env_file_path();
            let created =
                init::run_init(&collection, db::ENDPOINT, read_env, &env_file_path).await?;
            Ok(format!("Collection '{}' is ready.", created.as_str()))
        }
    }
}

/// Prints the summary itself on failure, so it appears before the error line.
async fn run_index_command(library: &Path, collection: &str) -> Result<String, error::AppError> {
    let endpoints = endpoints::Endpoints {
        database: db::ENDPOINT,
        ollama: embed::ENDPOINT,
    };
    let read_env = |name: &str| std::env::var(name).ok();
    let env_file_path = config::default_env_file_path();
    let report = index::run_index(
        library,
        collection,
        &endpoints,
        read_env,
        &env_file_path,
        &mut |line| eprintln!("{line}"),
    )
    .await?;
    let outcome: index::IndexOutcome = index::outcome_of(&report);
    match outcome.failure {
        None => Ok(outcome.summary),
        Some(failure) => {
            println!("{}", outcome.summary);
            Err(failure)
        }
    }
}

async fn run_search_command(
    question: &str,
    collection: &str,
    limit: usize,
    output: search::OutputMode,
) -> Result<String, error::AppError> {
    let endpoints = endpoints::Endpoints {
        database: db::ENDPOINT,
        ollama: embed::ENDPOINT,
    };
    let read_env = |name: &str| std::env::var(name).ok();
    let env_file_path = config::default_env_file_path();
    let hits = search::run_search(
        question,
        collection,
        limit,
        &endpoints,
        read_env,
        &env_file_path,
    )
    .await?;
    Ok(search::render(&hits, collection, output))
}
