#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::styling::{Ansi256Color, Color, RgbColor, Style, Styles};
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use dot_git::theme::{self, ColorDepth, Role};

#[derive(Parser)]
#[command(version, about = "A Git Workbench", styles = styles(), max_term_width = 100)]
struct Cli {
    #[arg(short = 'C', long, global = true, default_value = ".")]
    directory: PathBuf,
    #[arg(long, global = true)]
    no_mouse: bool,
    #[command(subcommand)]
    command: Option<Start>,
    #[arg(
        long,
        value_name = "SHELL",
        exclusive = true,
        help = "Generate shell completions"
    )]
    completions: Option<Shell>,
    #[arg(long, exclusive = true, help = "Print the JSON schema for config.json")]
    schema: bool,
    #[arg(long, exclusive = true, help = "Print the default configuration")]
    default_config: bool,
}

#[derive(Subcommand)]
enum Start {
    Log,
    Compare { left: String, right: String },
}

fn styles() -> Styles {
    let depth = ColorDepth::detect();
    let paint = |role: Role| {
        Style::new().fg_color(Some(match role.color().at_depth(depth) {
            theme::Color::Ansi(index) => Ansi256Color(index)
                .into_ansi()
                .map_or(Color::Ansi256(Ansi256Color(index)), Color::Ansi),
            theme::Color::Rgb(red, green, blue) => Color::Rgb(RgbColor(red, green, blue)),
        }))
    };
    Styles::styled()
        .header(paint(Role::Accent).bold())
        .usage(paint(Role::Accent).bold())
        .literal(paint(Role::Plain).bold())
        .placeholder(paint(Role::Muted))
        .error(paint(Role::Danger).bold())
        .valid(paint(Role::Success))
        .invalid(paint(Role::Warning))
        .context(paint(Role::Muted))
}

fn print_embedded(content: &str) {
    print!("{content}");
    if !content.ends_with('\n') {
        println!();
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(shell) = cli.completions {
        clap_complete::generate(
            shell,
            &mut Cli::command(),
            "dot-git",
            &mut std::io::stdout(),
        );
        return ExitCode::SUCCESS;
    }
    if cli.schema {
        print_embedded(dot_git::config::SCHEMA_JSON);
        return ExitCode::SUCCESS;
    }
    if cli.default_config {
        print_embedded(dot_git::config::DEFAULT_CONFIG_JSON);
        return ExitCode::SUCCESS;
    }
    let start = match cli.command {
        Some(Start::Log) => dot_git::app::Start::History,
        Some(Start::Compare { left, right }) => dot_git::app::Start::Compare(left, right),
        None => dot_git::app::Start::Changes,
    };
    match dot_git::app::run(&cli.directory, start, !cli.no_mouse) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("dot-git: {message}");
            ExitCode::FAILURE
        }
    }
}
