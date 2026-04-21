use crate::cache;
use crate::cli::SortOrder;
use crate::fetch::fetch_html;
use crate::models::Paper;
use crate::parse::{parse_abs, parse_listing, parse_search};
use anyhow::{Context, Result, anyhow};
use futures::stream::{FuturesUnordered, StreamExt};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[allow(clippy::too_many_arguments)]
pub async fn search(
    query: &str,
    limit: usize,
    start: usize,
    sort: SortOrder,
    from: Option<String>,
    to: Option<String>,
    json: bool,
    bypass_cache: bool,
) -> Result<()> {
    // Always use the advanced search endpoint so sort + date filter work uniformly.
    let q = urlencoding::encode(query);
    let order = sort.as_arxiv_param();
    let date_filter = if from.is_some() || to.is_some() {
        "date_range"
    } else {
        "all_dates"
    };
    let mut url = format!(
        "https://arxiv.org/search/advanced?advanced=&terms-0-operator=AND\
         &terms-0-term={q}&terms-0-field=all\
         &classification-physics_archives=all\
         &classification-include_cross_list=include\
         &date-filter_by={date_filter}\
         &abstracts=show&size=50&order={order}&start={start}"
    );
    if let Some(f) = &from {
        url.push_str(&format!("&date-from_date={f}"));
    }
    if let Some(t) = &to {
        url.push_str(&format!("&date-to_date={t}"));
    }

    let html = fetch_html(&url, bypass_cache).await?;
    let mut papers = parse_search(&html);
    papers.truncate(limit);
    emit(&papers, json);
    Ok(())
}

pub async fn show(id: &str, json: bool, bypass_cache: bool) -> Result<()> {
    let url = Paper::abs_url(id);
    let html = fetch_html(&url, bypass_cache).await?;
    let paper = parse_abs(&html, id);
    if json {
        println!("{}", serde_json::to_string_pretty(&paper)?);
    } else {
        print_paper(&paper, true);
    }
    Ok(())
}

pub async fn list(category: &str, limit: usize, json: bool, bypass_cache: bool) -> Result<()> {
    let show = limit.max(25);
    let url = format!("https://arxiv.org/list/{category}/current?skip=0&show={show}");
    let html = fetch_html(&url, bypass_cache).await?;
    let mut papers = parse_listing(&html);
    papers.truncate(limit);
    emit(&papers, json);
    Ok(())
}

pub async fn download_many(
    ids: Vec<String>,
    dir: String,
    output: Option<String>,
    concurrency: usize,
) -> Result<()> {
    if output.is_some() && ids.len() != 1 {
        return Err(anyhow!("--output can only be used with a single id"));
    }
    let dir = PathBuf::from(&dir);
    tokio::fs::create_dir_all(&dir).await.ok();

    let total_papers = ids.len() as u64;
    let mp = MultiProgress::new();
    let concurrency = concurrency.max(1);

    // Overall header bar: shows N/total, bytes, rate, ETA across the whole batch.
    let overall = mp.add(ProgressBar::new(total_papers));
    overall.set_style(
        ProgressStyle::with_template(
            "{prefix:.bold.cyan} {bar:40.green/dim} {pos}/{len} papers • \
             {msg} • elapsed {elapsed_precise} • ETA {eta}",
        )
        .unwrap(),
    );
    overall.set_prefix("OVERALL");
    overall.enable_steady_tick(std::time::Duration::from_millis(250));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let start = std::time::Instant::now();

    let update_msg = {
        let overall = overall.clone();
        let total_bytes = total_bytes.clone();
        move || {
            let b = total_bytes.load(Ordering::Relaxed);
            let secs = start.elapsed().as_secs_f64().max(0.001);
            let mbps = (b as f64) / 1_048_576.0 / secs;
            overall.set_message(format!(
                "{:.1} MB @ {:.2} MB/s",
                b as f64 / 1_048_576.0,
                mbps
            ));
        }
    };

    let mut stream = FuturesUnordered::new();
    let mut iter = ids.into_iter();
    let single_output = output;

    for _ in 0..concurrency {
        if let Some(id) = iter.next() {
            let dest = match &single_output {
                Some(o) => PathBuf::from(o),
                None => dir.join(format!("{id}.pdf")),
            };
            let pb = mp.add(ProgressBar::new(0));
            stream.push(download_one(id, dest, pb, total_bytes.clone()));
        }
    }

    let mut had_error = false;
    let mut succeeded = 0u64;
    let mut failed = 0u64;
    while let Some(res) = stream.next().await {
        match res {
            Ok(()) => succeeded += 1,
            Err(e) => {
                failed += 1;
                had_error = true;
                mp.suspend(|| eprintln!("✗ {e:#}"));
            }
        }
        overall.inc(1);
        update_msg();

        if let Some(id) = iter.next() {
            let dest = dir.join(format!("{id}.pdf"));
            let pb = mp.add(ProgressBar::new(0));
            stream.push(download_one(id, dest, pb, total_bytes.clone()));
        }
    }

    update_msg();
    let elapsed = start.elapsed().as_secs_f64();
    let mb = total_bytes.load(Ordering::Relaxed) as f64 / 1_048_576.0;
    let summary = format!(
        "done — {succeeded} ok, {failed} failed, {mb:.1} MB in {elapsed:.1}s \
         ({:.2} MB/s, {:.2}s/paper)",
        mb / elapsed.max(0.001),
        elapsed / total_papers.max(1) as f64
    );
    overall.finish_with_message(summary.clone());
    println!("{summary}");

    if had_error {
        Err(anyhow!("{failed} download(s) failed"))
    } else {
        Ok(())
    }
}

async fn download_one(
    id: String,
    dest: PathBuf,
    pb: ProgressBar,
    total_bytes: Arc<AtomicU64>,
) -> Result<()> {
    let url = Paper::pdf_url(&id);
    // Each downloader gets a freshly rotated UA from ua_generator (the same
    // underlying crate that powers spider_fingerprint's rotation).
    let ua = ua_generator::ua::spoof_ua();
    let client = reqwest::Client::builder().user_agent(ua).build()?;
    let resp = client
        .get(&url)
        .header("Accept", "application/pdf,text/html;q=0.9,*/*;q=0.8")
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Accept-Encoding", "gzip, deflate, br")
        .header("Referer", &Paper::abs_url(&id))
        .header("Sec-Fetch-Dest", "document")
        .header("Sec-Fetch-Mode", "navigate")
        .header("Sec-Fetch-Site", "same-origin")
        .header("Upgrade-Insecure-Requests", "1")
        .send()
        .await
        .with_context(|| format!("request failed: {id}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!("{id}: HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    pb.set_length(total);
    pb.set_style(
        ProgressStyle::with_template(
            "  {prefix:12.yellow} {bar:30.cyan/blue} {bytes:>9}/{total_bytes:<9} \
             {bytes_per_sec:>10} {msg}",
        )
        .unwrap(),
    );
    pb.set_prefix(id.clone());
    pb.enable_steady_tick(std::time::Duration::from_millis(200));

    let mut file = tokio::fs::File::create(&dest).await?;
    let mut stream = resp.bytes_stream();
    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        let n = chunk.len() as u64;
        pb.inc(n);
        total_bytes.fetch_add(n, Ordering::Relaxed);
    }
    file.flush().await?;
    pb.finish_and_clear();
    Ok(())
}

pub fn open_paper(id: &str, pdf: bool) -> Result<()> {
    let url = if pdf {
        Paper::pdf_url(id)
    } else {
        Paper::abs_url(id)
    };
    open::that(&url).with_context(|| format!("failed to open {url}"))?;
    println!("opened {url}");
    Ok(())
}

pub async fn cache_path() -> Result<()> {
    println!("{}", cache::cache_dir().display());
    Ok(())
}

pub async fn cache_clear() -> Result<()> {
    let n = cache::clear().await?;
    println!("removed {n} cached file(s)");
    Ok(())
}

fn emit(papers: &[Paper], json: bool) {
    if json {
        println!("{}", serde_json::to_string_pretty(papers).unwrap());
        return;
    }
    if papers.is_empty() {
        println!("(no results)");
        return;
    }
    for p in papers {
        print_paper(p, false);
        println!();
    }
}

fn print_paper(p: &Paper, full: bool) {
    println!("[{}] {}", p.id, p.title);
    if !p.authors.is_empty() {
        println!("  authors: {}", p.authors.join(", "));
    }
    if !p.categories.is_empty() {
        println!("  subjects: {}", p.categories.join("; "));
    }
    if let Some(s) = &p.submitted {
        println!("  {s}");
    }
    println!("  {}", p.abs_url);
    if full {
        if let Some(a) = &p.abstract_text {
            println!("\n{a}");
        }
    }
}

// Silence unused-path warning
#[allow(dead_code)]
fn _unused(_: &Path) {}
