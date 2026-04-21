use crate::cache;
use anyhow::{Context, Result, anyhow};
use spider::website::Website;

/// Fetch a single URL's HTML via spider-rs (no link following).
/// Uses on-disk cache unless `bypass_cache` is true.
pub async fn fetch_html(url: &str, bypass_cache: bool) -> Result<String> {
    if !bypass_cache {
        if let Some(cached) = cache::get(url).await {
            return Ok(cached);
        }
    }

    // NOTE: arxiv's robots.txt disallows /search. This CLI issues user-initiated
    // single-page fetches (not a crawler), comparable to curl, so robots is not
    // enforced here. Users should still avoid rapid repeated requests.
    // With the `ua_generator` feature enabled on spider, leaving user_agent at
    // its default causes spider_fingerprint to rotate realistic UAs per request.
    let mut website = Website::new(url)
        .with_limit(1)
        .with_depth(0)
        .with_respect_robots_txt(false)
        .with_delay(0)
        .build()
        .map_err(|e| anyhow!("failed to build website: {e:?}"))?;

    let mut rx = website.subscribe(4);
    let handle = tokio::spawn(async move {
        if let Ok(page) = rx.recv().await {
            Some(page.get_html())
        } else {
            None
        }
    });

    website.scrape().await;
    website.unsubscribe();

    let html = if let Some(html) = handle.await.ok().flatten() {
        html
    } else if let Some(pages) = website.get_pages() {
        pages
            .iter()
            .next()
            .map(|p| p.get_html())
            .ok_or_else(|| anyhow!("no content fetched from {url}"))?
    } else {
        return Err(anyhow!("no content fetched from {url}")).context("spider returned empty");
    };

    let _ = cache::put(url, &html).await;
    Ok(html)
}
