//! Binario de SYON. Es el único sitio que toca el entorno y la consola; la lógica está en el engine.

#![windows_subsystem = "windows"]

mod chat_input;
mod cli;
mod commands;
mod credentials;
mod events;
mod import;
mod rewards;
mod tui;
mod webhooks;

use cli::Command;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().is_none() {
        return commands::ui();
    }

    let command = match cli::parse(args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}\n\n{}", cli::USAGE);
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Run => commands::run(),
        Command::Ui => commands::ui(),
        Command::Login(platform) => commands::login(platform),
        Command::Tts(text) => commands::tts(&text),
        Command::Music(command) => commands::music(command),
        Command::Rewards(command) => commands::rewards(command),
        Command::Overlay(command) => commands::overlay(command),
        Command::Webhooks(command) => commands::webhooks(command),
        Command::Import(command) => commands::import(command),
        Command::Version => {
            println!("syon {}", commands::VERSION);
            ExitCode::SUCCESS
        }
        Command::Help => {
            println!("{}", cli::USAGE);
            ExitCode::SUCCESS
        }
    }
}
