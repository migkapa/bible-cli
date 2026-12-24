mod ai;
mod bookmarks;
mod books;
mod cache;
mod cli;
mod commands;
mod diff;
mod hashing;
mod memorize;
mod moods;
mod output;
mod plans;
mod reference;
mod suggest;
mod topics;
mod tui;
mod verses;

use anyhow::Result;
use clap::{CommandFactory, Parser};

use crate::cli::{Cli, Commands, TranslationAction};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Commands that touch the network keep Rust's ignored SIGPIPE, so a write
    // to a closed socket surfaces as an error instead of silently killing the
    // process. Everything else (including `translation list`) exits quietly
    // when piped into `head`.
    let uses_network = match &cli.command {
        Commands::Ai(_) => true,
        Commands::Cache(args) => args.preload,
        Commands::Translation(args) => matches!(args.action, TranslationAction::Add(_)),
        _ => false,
    };
    if !uses_network {
        restore_default_sigpipe();
    }

    // Completions need no cache or data; handle before any loading.
    if let Commands::Completions(args) = &cli.command {
        let mut cmd = Cli::command();
        let bin = cmd.get_name().to_string();
        clap_complete::generate(args.shell, &mut cmd, bin, &mut std::io::stdout());
        return Ok(());
    }

    // Resolve the active translation: --translation flag > configured default > "kjv".
    let root = cli
        .data_dir
        .clone()
        .unwrap_or_else(cache::default_cache_root);
    let translation = match cli.translation.as_deref() {
        Some(id) => cache::normalize_translation_id(id)?,
        None => cache::load_default_translation(&root)
            .and_then(|id| match cache::normalize_translation_id(&id) {
                Ok(id) => Some(id),
                Err(_) => {
                    // A hand-edited config must not lock the user out of
                    // `bible translation default <id>`, which repairs it.
                    eprintln!(
                        "warning: ignoring invalid default translation '{}' in config.json",
                        id
                    );
                    None
                }
            })
            .unwrap_or_else(|| cache::DEFAULT_TRANSLATION.to_string()),
    };
    let paths = cache::CachePaths::new(root, translation);
    let output = output::OutputStyle::new(cli.color, cli.resolved_format());

    match &cli.command {
        Commands::Cache(args) => commands::run_cache(args, &paths),
        Commands::Read(args) => commands::run_read(args, &paths, &output),
        Commands::Search(args) => commands::run_search(args, &paths, &output),
        Commands::Today(args) => commands::run_today(args, &paths, &output),
        Commands::Random(args) => commands::run_random(args, &paths, &output),
        Commands::Echo(args) => commands::run_echo(args, &paths, &output),
        Commands::Mood(args) => commands::run_mood(args, &paths, &output),
        Commands::Ai(args) => commands::run_ai(args, &paths, &output).await,
        Commands::Tui(args) => commands::run_tui(args, &paths),
        Commands::Parallel(args) => commands::run_parallel(args, &paths, &output),
        Commands::Diff(args) => commands::run_diff(args, &paths, &output),
        Commands::Plan(args) => commands::run_plan(args, &paths, &output),
        Commands::Export(args) => commands::run_export(args, &paths, &output),
        Commands::Topic(args) => commands::run_topic(args, &paths, &output),
        Commands::Books(args) => commands::run_books(args, &paths, &output),
        Commands::Memorize(args) => commands::run_memorize(args, &paths, &output),
        Commands::Bookmark(args) => commands::run_bookmark(args, &paths, &output),
        Commands::Translation(args) => commands::run_translation(args, &paths),
        Commands::Completions(_) => unreachable!("handled above"),
    }
}

/// Exit quietly when stdout is a closed pipe (`bible search love | head`), as
/// Unix tools do, instead of panicking inside `println!`. Rust ignores SIGPIPE
/// by default, which turns every write to a closed pipe into an error.
#[cfg(unix)]
fn restore_default_sigpipe() {
    // SAFETY: restoring the default disposition of a signal is async-signal-safe
    // and has no effect beyond how this process reacts to SIGPIPE.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn restore_default_sigpipe() {}
