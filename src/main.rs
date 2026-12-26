use std::process::ExitCode;

use anyhow::Result;
use otti_dashboard::constant::{
    COMMAND_HEALTHCHECK, COMMAND_SERVE, DEFAULT_LISTEN_ADDRESS, DEFAULT_LOG_FILTER,
    EXIT_CODE_ERROR, EXIT_CODE_UNHEALTHY, HEALTHZ_PATH, HELP_ARGUMENTS, LISTEN_ENV, LOG_FILTER_ENV,
    PROGRAM_NAME, READYZ_PATH, USAGE_TEXT,
};
use otti_dashboard::{live, otti, server};

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env(LOG_FILTER_ENV)
                .unwrap_or_else(|_| DEFAULT_LOG_FILTER.into()),
        )
        .with_writer(std::io::stderr)
        .init();
    match run_cli() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{PROGRAM_NAME}: {error:#}");
            ExitCode::from(EXIT_CODE_ERROR)
        }
    }
}

fn run_cli() -> Result<ExitCode> {
    match std::env::args().nth(1).as_deref() {
        Some(COMMAND_SERVE) => serve_command(),
        Some(COMMAND_HEALTHCHECK) => run_healthcheck(std::env::args().nth(2).as_deref()),
        Some(argument) if HELP_ARGUMENTS.contains(&argument) => {
            print!("{USAGE_TEXT}");
            Ok(ExitCode::SUCCESS)
        }
        None => {
            print!("{USAGE_TEXT}");
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => anyhow::bail!("unknown command `{other}`\n\n{USAGE_TEXT}"),
    }
}

fn serve_command() -> Result<ExitCode> {
    let config = server::Config {
        listen: std::env::var(LISTEN_ENV).unwrap_or_else(|_| DEFAULT_LISTEN_ADDRESS.to_owned()),
        settings: live::Settings::get_settings_from_env()?,
        otti: otti::Settings::get_settings_from_env(),
    };
    tokio::runtime::Runtime::new()?.block_on(server::serve(config))?;
    Ok(ExitCode::SUCCESS)
}

fn run_healthcheck(path: Option<&str>) -> Result<ExitCode> {
    let path = match path.unwrap_or(HEALTHZ_PATH) {
        HEALTHZ_PATH => HEALTHZ_PATH,
        READYZ_PATH => READYZ_PATH,
        other => {
            anyhow::bail!("healthcheck path must be {HEALTHZ_PATH} or {READYZ_PATH}, got `{other}`")
        }
    };
    if server::check_local_health(path)? {
        return Ok(ExitCode::SUCCESS);
    }
    Ok(ExitCode::from(EXIT_CODE_UNHEALTHY))
}
