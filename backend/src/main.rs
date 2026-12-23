//! Command line of Photodyssey.

use std::collections::HashMap;
use std::error::Error;
use std::io::{BufRead as _, IsTerminal as _};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use photodyssey::authentication::password::PasswordHashing;
use photodyssey::configuration::{self, ServerConfiguration};
use photodyssey::domain::system_clock;
use photodyssey::imaging::Tools;
use photodyssey::services::{Accounts, Library};
use photodyssey::storage::Database;

#[derive(Parser)]
#[command(version, about = "Organise and annotate a photo collection")]
struct CommandLine {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server, configured by the `PHOTODYSSEY_*` variables of the environment
    /// or of a `.env` file.
    Serve,
    /// Manage admin accounts in the data directory.
    #[command(subcommand)]
    Account(AccountCommand),
    /// Write the `OpenAPI` description of the API.
    Openapi {
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Subcommand)]
enum AccountCommand {
    /// Create an admin account.
    Create {
        #[arg(long)]
        username: String,
        #[arg(long)]
        display_name: String,
        #[command(flatten)]
        password: PasswordSource,
    },
    /// Set a new password and end the sessions of the account.
    ResetPassword {
        #[arg(long)]
        username: String,
        #[command(flatten)]
        password: PasswordSource,
    },
}

#[derive(Args)]
struct PasswordSource {
    /// Read the password from the first line of standard input instead of prompting.
    #[arg(long)]
    password_from_standard_input: bool,
}

impl PasswordSource {
    fn read(&self) -> Result<String, Box<dyn Error>> {
        if self.password_from_standard_input {
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line)?;
            return Ok(line.trim_end_matches(['\r', '\n']).to_owned());
        }
        let password = rpassword::prompt_password("Password: ")?;
        if rpassword::prompt_password("Password again: ")? != password {
            return Err("the two passwords differ".into());
        }
        Ok(password)
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let command_line = CommandLine::parse();
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();
    match run(command_line.command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The variables of the environment, completed by those of a `.env` file in the current
/// directory or one of its parents.
fn read_environment() -> Result<impl Fn(&str) -> Option<String>, Box<dyn Error>> {
    let file: HashMap<String, String> = match dotenvy::dotenv_iter() {
        Ok(variables) => variables
            .collect::<Result<_, _>>()
            .map_err(|error| format!("the .env file cannot be read: {error}"))?,
        Err(error) if error.not_found() => HashMap::new(),
        Err(error) => return Err(format!("the .env file cannot be read: {error}").into()),
    };
    Ok(move |name: &str| std::env::var(name).ok().or_else(|| file.get(name).cloned()))
}

async fn run(command: Command) -> Result<(), Box<dyn Error>> {
    match command {
        Command::Serve => serve().await,
        Command::Account(command) => manage_account(command).await,
        Command::Openapi { output } => {
            let mut document = photodyssey::http::openapi_document().to_pretty_json()?;
            document.push('\n');
            std::fs::write(output, document)?;
            Ok(())
        }
    }
}

async fn manage_account(command: AccountCommand) -> Result<(), Box<dyn Error>> {
    let data_directory = configuration::data_directory(read_environment()?)?;
    let database = Database::open(&data_directory).await?;
    let accounts = Accounts::new(database.clone(), PasswordHashing::new()?, system_clock());
    match command {
        AccountCommand::Create {
            username,
            display_name,
            password,
        } => {
            accounts
                .create(&username, &display_name, password.read()?)
                .await?;
            println!("Account {username} created.");
        }
        AccountCommand::ResetPassword { username, password } => {
            accounts.reset_password(&username, password.read()?).await?;
            println!("Password of {username} changed; its sessions are closed.");
        }
    }
    database.close().await;
    Ok(())
}

async fn serve() -> Result<(), Box<dyn Error>> {
    let configuration = ServerConfiguration::read(read_environment()?)?;
    Tools::new(configuration.library.tools.clone())
        .check()
        .await?;
    if configuration.library.source_roots.is_empty() {
        tracing::warn!(
            "{} is not set: no source directory can be added",
            configuration::SOURCE_ROOTS
        );
    }
    let database = Database::open(&configuration.data_directory).await?;
    let library = Library::new(database.clone(), configuration.library, system_clock());
    let application = photodyssey::http::application(
        configuration.http,
        database.clone(),
        system_clock(),
        library.clone(),
    )?;
    let listener = tokio::net::TcpListener::bind(configuration.listen_address).await?;
    library.start().await?;
    tracing::info!(address = %listener.local_addr()?, "listening");
    axum::serve(
        listener,
        application.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_requested())
    .await?;
    library.shutdown().await;
    database.close().await;
    tracing::info!("stopped");
    Ok(())
}

/// Resolves on Control + C or, on Unix, on the termination signal that containers receive.
async fn shutdown_requested() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}
