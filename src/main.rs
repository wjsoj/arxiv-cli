mod cache;
mod cli;
mod commands;
mod fetch;
mod models;
mod parse;

use anyhow::Result;
use clap::Parser;
use cli::{CacheAction, Cli, Command};

#[tokio::main]
async fn main() -> Result<()> {
    let args = Cli::parse();
    let nc = args.no_cache;
    match args.command {
        Command::Search {
            query,
            limit,
            start,
            sort,
            from,
            to,
            json,
        } => commands::search(&query, limit, start, sort, from, to, json, nc).await,
        Command::Show { id, json } => commands::show(&id, json, nc).await,
        Command::List { category, limit, json } => commands::list(&category, limit, json, nc).await,
        Command::Download {
            ids,
            dir,
            output,
            concurrency,
        } => commands::download_many(ids, dir, output, concurrency).await,
        Command::Open { id, pdf } => commands::open_paper(&id, pdf),
        Command::Cache { action } => match action {
            CacheAction::Path => commands::cache_path().await,
            CacheAction::Clear => commands::cache_clear().await,
        },
    }
}
