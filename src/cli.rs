use clap::{Parser, Subcommand, ValueEnum};

const LONG_ABOUT: &str = "\
arxiv-spider — a no-API, scrape-based command-line client for arXiv.

Fetches arxiv.org pages directly using spider-rs and parses HTML locally, so
you never need an API key. Supports search, metadata lookup, category listing,
concurrent PDF downloads, opening papers in the browser, and an on-disk HTML
cache. HTTP requests rotate user agents via ua_generator / spider_fingerprint.

Tip: wrap long queries in quotes; ids look like `2401.12345` or `cs.CL/0001001`.";

#[derive(Parser, Debug)]
#[command(
    name = "arxiv-spider",
    author,
    version,
    about = "arXiv CLI powered by spider-rs — search, show, list, download, open",
    long_about = LONG_ABOUT,
    propagate_version = true,
    arg_required_else_help = true,
)]
pub struct Cli {
    /// Bypass the local HTML cache for this invocation
    #[arg(long, global = true, help = "Skip reading/writing the local HTML cache")]
    pub no_cache: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum SortOrder {
    /// Default arXiv relevance ranking
    Relevance,
    /// Most recently announced first
    NewestAnnounced,
    /// Oldest announced first
    OldestAnnounced,
    /// Most recently submitted first
    NewestSubmitted,
    /// Oldest submitted first
    OldestSubmitted,
}

impl SortOrder {
    pub fn as_arxiv_param(self) -> &'static str {
        match self {
            SortOrder::Relevance => "",
            SortOrder::NewestAnnounced => "-announced_date_first",
            SortOrder::OldestAnnounced => "announced_date_first",
            SortOrder::NewestSubmitted => "-submitted_date",
            SortOrder::OldestSubmitted => "submitted_date",
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Full-text search on arxiv.org/search/advanced
    #[command(
        visible_alias = "s",
        long_about = "Run a full-text search against arxiv.org/search/advanced.\n\
                      Supports pagination (--start), sort orders, and submission\n\
                      date filtering (--from / --to, YYYY-MM-DD)."
    )]
    Search {
        /// Free-text query (quote multi-word phrases)
        #[arg(value_name = "QUERY")]
        query: String,

        /// Max results to keep from the page
        #[arg(short, long, default_value_t = 25, value_name = "N")]
        limit: usize,

        /// Skip N results (arxiv returns 50 per page, so use 0/50/100/...)
        #[arg(long, default_value_t = 0, value_name = "OFFSET")]
        start: usize,

        /// Result ordering
        #[arg(long, value_enum, default_value_t = SortOrder::Relevance)]
        sort: SortOrder,

        /// Submission date lower bound (YYYY-MM-DD)
        #[arg(long, value_name = "YYYY-MM-DD")]
        from: Option<String>,

        /// Submission date upper bound (YYYY-MM-DD)
        #[arg(long, value_name = "YYYY-MM-DD")]
        to: Option<String>,

        /// Emit machine-readable JSON instead of a table
        #[arg(long)]
        json: bool,
    },

    /// Show a paper's metadata and abstract by arXiv id
    #[command(
        visible_alias = "get",
        long_about = "Fetch /abs/<id> and print title, authors, subjects, submission\n\
                      date, and the full abstract."
    )]
    Show {
        /// arXiv id, e.g. 2401.12345 or cs.CL/0001001
        #[arg(value_name = "ID")]
        id: String,

        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Browse the newest papers in an arXiv category
    #[command(
        visible_alias = "ls",
        long_about = "List recent papers in a category (e.g. cs.CL, physics.comp-ph,\n\
                      math.AG). Uses /list/<cat>/current?show=<limit>."
    )]
    List {
        /// Category code, e.g. cs.CL, physics.comp-ph, math.AG
        #[arg(value_name = "CATEGORY")]
        category: String,

        /// Max number of papers to return
        #[arg(short, long, default_value_t = 25, value_name = "N")]
        limit: usize,

        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Download one or more PDFs concurrently with live progress
    #[command(
        visible_alias = "dl",
        long_about = "Download PDFs for one or more arXiv ids. Runs up to --concurrency\n\
                      transfers in parallel and shows per-file + overall progress\n\
                      (bytes, rate, ETA). Each request uses a rotated User-Agent."
    )]
    Download {
        /// One or more arXiv ids
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,

        /// Destination directory; files are written as <id>.pdf
        #[arg(short = 'd', long, default_value = ".", value_name = "DIR")]
        dir: String,

        /// Single-file output path (only valid with exactly one id)
        #[arg(short, long, value_name = "PATH")]
        output: Option<String>,

        /// Max concurrent transfers
        #[arg(short = 'j', long, default_value_t = 3, value_name = "N")]
        concurrency: usize,
    },

    /// Open a paper in the default browser
    #[command(long_about = "Open arxiv.org/abs/<id> (or /pdf/<id> with --pdf) in the\n\
                            OS default browser.")]
    Open {
        /// arXiv id
        #[arg(value_name = "ID")]
        id: String,

        /// Open the PDF URL instead of the abstract page
        #[arg(long)]
        pdf: bool,
    },

    /// Inspect or clear the on-disk HTML cache
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
}

#[derive(Subcommand, Debug)]
pub enum CacheAction {
    /// Print the cache directory path
    Path,
    /// Delete all cached HTML files
    Clear,
}
