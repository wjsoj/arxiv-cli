# arxiv-spider

> A no-API, scrape-based command-line client for [arXiv.org](https://arxiv.org), written in Rust and powered by [spider-rs](https://github.com/spider-rs/spider).

Search papers, read abstracts, browse categories and download PDFs — all from your terminal, without signing up for anything. No API key, no rate-limit quotas on the app side, no account.

[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange?logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## Features

- **Full-text search** against `arxiv.org/search/advanced` with pagination, sort order and submission-date filtering.
- **Metadata lookup** by arXiv id — title, authors, subjects, submission date, full abstract.
- **Category browsing** for any arXiv archive (`cs.CL`, `physics.comp-ph`, `math.AG`, …).
- **Concurrent PDF downloads** with per-file and overall live progress, throughput, ETA.
- **User-agent rotation** per request via `ua_generator` / `spider_fingerprint`.
- **On-disk HTML cache** (6-hour TTL) for near-instant re-runs of `show` / `search` / `list`.
- **JSON output** on every read command for scripting and pipelines.
- **`open`** a paper in your default browser (abstract or PDF).

> [!NOTE]
> arxiv-spider scrapes HTML. It does **not** depend on the official arXiv API or on any hosted service. All parsing happens locally.

## Install

Requires Rust 1.80+ and (on Linux) the [`mold`](https://github.com/rui314/mold) linker — remove the `.cargo/config.toml` if you don't have it.

```bash
cargo install arxiv-spider

# or from source
git clone https://github.com/wjsoj/arxiv-cli.git
cd arxiv-cli
cargo install --path .
```

Or just build locally:

```bash
cargo build --release
./target/release/arxiv-spider --help
```

## Quick start

```bash
# Full-text search
arxiv-spider search "diffusion model" --limit 10 --sort newest-submitted

# Limit to a submission date range
arxiv-spider search "transformer" --from 2024-01-01 --to 2024-06-30

# Show a paper's metadata + abstract
arxiv-spider show 2401.12345

# List the newest papers in a category
arxiv-spider list cs.CL --limit 25

# Download one or many PDFs concurrently
arxiv-spider download 2401.12345 2401.23456 -d ~/Documents/arxiv -j 4

# Open in the browser
arxiv-spider open 2401.12345           # abstract page
arxiv-spider open 2401.12345 --pdf     # PDF

# JSON output for scripting
arxiv-spider list physics.comp-ph --limit 100 --json | jq '.[].id'
```

Every subcommand has a short alias: `s`, `get`, `ls`, `dl`.

## Commands

| Command              | Alias  | What it does                                                 |
| -------------------- | ------ | ------------------------------------------------------------ |
| `search <query>`     | `s`    | Full-text search (pagination, sort, date range, JSON)        |
| `show <id>`          | `get`  | Fetch `/abs/<id>` and print full metadata + abstract         |
| `list <category>`    | `ls`   | List recent papers in an arXiv category                      |
| `download <id>...`   | `dl`   | Concurrent PDF downloads with live progress bars             |
| `open <id>`          | —      | Open the abstract (or PDF with `--pdf`) in the default browser |
| `cache path\|clear`  | —      | Inspect / clear the on-disk HTML cache                       |

Run `arxiv-spider <command> --help` for full flag reference.

## Example: bulk download

Fetch the newest 100 computational-physics papers to `~/Documents/arxiv`:

```bash
ids=$(arxiv-spider list physics.comp-ph --limit 100 --json | jq -r '.[].id')
arxiv-spider download ${=ids} -d ~/Documents/arxiv -j 4
```

Observed on a home connection: **100 PDFs (~627 MB) in ~180 s**, no throttling from arXiv.

> [!IMPORTANT]
> arXiv's `robots.txt` asks for a 15-second crawl delay for bots. This CLI issues user-initiated single-page fetches (comparable to `curl`) rather than crawling, but please keep `-j` modest and avoid sustained bulk jobs — the service is a free public good.

## How it works

```
               ┌──────────────┐
   query  ───► │  spider-rs   │ ──► HTML  ──► scraper (CSS) ──► Paper { ... }
               │  (HTTP GET)  │
               └──────────────┘
                      ▲
              UA rotation via
         ua_generator / spider_fingerprint
```

- **`spider-rs`** does the HTTP fetch for HTML pages (`/abs`, `/search/advanced`, `/list`) with rotating user agents.
- **`scraper`** parses the returned HTML using CSS selectors specific to each page type.
- **`reqwest`** streams PDFs directly from `/pdf/<id>`, each request getting its own rotated UA.
- **`indicatif`** drives a multi-bar progress UI for concurrent downloads.
- **Local HTML cache** is keyed by SHA-256(url), stored under `$XDG_CACHE_HOME/arxiv-spider/`.

## Configuration

| Flag             | Scope   | Default | Description                                     |
| ---------------- | ------- | ------- | ----------------------------------------------- |
| `--no-cache`     | global  | off     | Skip read/write of the on-disk HTML cache       |
| `-j, --concurrency` | `download` | 3  | Max parallel PDF transfers                      |
| `-d, --dir`      | `download` | `.`  | Destination directory                           |
| `--sort`         | `search` | `relevance` | `newest-announced` / `oldest-announced` / `newest-submitted` / `oldest-submitted` |
| `--from`/`--to`  | `search` | —       | Submission-date bounds (`YYYY-MM-DD`)           |
| `--start`        | `search` | 0       | Result offset for pagination                    |
| `--json`         | read cmds | off   | Emit machine-readable JSON                      |

## Cache

```bash
arxiv-spider cache path     # print cache directory
arxiv-spider cache clear    # delete all cached HTML
```

Entries expire after 6 hours. Pass `--no-cache` on any command to bypass it for a single invocation.

## Project layout

```
src/
├── main.rs       # entry point + tokio runtime
├── cli.rs        # clap definitions
├── commands.rs   # business logic for every subcommand
├── fetch.rs      # spider-rs single-page fetch + cache layer
├── parse.rs      # scraper CSS rules for /abs, /search, /list
├── models.rs     # Paper struct (serde-serializable)
└── cache.rs      # SHA-256 keyed on-disk HTML cache
```

## Acknowledgements

- [spider-rs](https://github.com/spider-rs/spider) — the concurrent crawler doing the HTTP heavy lifting.
- [scraper](https://github.com/causal-agent/scraper) — ergonomic CSS selector parsing.
- [indicatif](https://github.com/console-rs/indicatif) — the multi-bar progress UI.
- arXiv itself — for being a free, open, and remarkably scrape-friendly archive of human knowledge.
