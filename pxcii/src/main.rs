//! `pxcii` entry point: argument parsing, dispatch and exit codes.

mod cli;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::cli::render_cmd;
use crate::cli::Failure;

/// Tokens that select a subcommand or ask for top-level help, so no default is inserted.
const EXPLICIT: [&str; 8] = [
    "render",
    "desktop",
    "serve",
    "help",
    "-h",
    "--help",
    "-V",
    "--version",
];

/// Single binary with three modes: render (default), desktop and serve.
#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// Mode to run.
    #[command(subcommand)]
    command: Command,
}

/// Modes of the binary.
#[derive(Debug, Subcommand)]
enum Command {
    /// Render an image as pseudo-graphics (the default).
    Render(render_cmd::RenderArgs),
    /// Open the desktop window (available from stage 6).
    Desktop,
    /// Serve the local web page (available from stage 7).
    Serve,
}

/// Adds `render` to the command line when it names no subcommand.
///
/// Flags belong to the render command too, so they are left in place after the inserted name.
fn with_default_subcommand(mut args: Vec<OsString>) -> Vec<OsString> {
    let explicit = args.get(1).is_some_and(|arg| {
        let arg = arg.to_string_lossy();
        EXPLICIT.contains(&arg.as_ref())
    });
    if !explicit {
        args.insert(1, OsString::from("render"));
    }
    args
}

/// Runs the parsed command line.
fn run(cli: Cli) -> Result<(), Failure> {
    match cli.command {
        Command::Render(args) => render_cmd::run(&args),
        Command::Desktop => Err(Failure::input("the desktop mode arrives in stage 6")),
        Command::Serve => Err(Failure::input("the web mode arrives in stage 7")),
    }
}

fn main() -> ExitCode {
    let args = with_default_subcommand(std::env::args_os().collect());
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            let code = error.exit_code();
            error.print().expect("writing the clap message cannot fail");
            return ExitCode::from(u8::try_from(code).unwrap_or(1));
        }
    };
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("pxcii: {}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}
