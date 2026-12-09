mod cli;
// Used from ACSRCH-00005 (index); remove then.
#[allow(dead_code)]
mod citation;
// Used from ACSRCH-00005 (index); remove then.
#[allow(dead_code)]
mod chunk;
mod collection;
mod config;
mod db;
// Used from ACSRCH-00005 (index); remove then.
#[allow(dead_code)]
mod embed;
mod error;
mod init;
mod schema;
// Used from ACSRCH-00005 (index) through citation and chunk; remove then.
#[allow(dead_code)]
mod spans;
// Used from ACSRCH-00005 (index) through citation and chunk; remove then.
#[allow(dead_code)]
mod styling_html;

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
        Command::Init { collection } => {
            let read_env = |name: &str| std::env::var(name).ok();
            let env_file_path = config::default_env_file_path();
            let created =
                init::run_init(&collection, db::ENDPOINT, read_env, &env_file_path).await?;
            Ok(format!("Collection '{}' is ready.", created.as_str()))
        }
    }
}
