use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const DEFAULT_TTL: Duration = Duration::from_secs(6 * 60 * 60);

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("arxiv-spider")
}

fn key_path(url: &str) -> PathBuf {
    let mut h = Sha256::new();
    h.update(url.as_bytes());
    let hex = hex::encode(h.finalize());
    cache_dir().join(format!("{hex}.html"))
}

pub async fn get(url: &str) -> Option<String> {
    let path = key_path(url);
    let meta = tokio::fs::metadata(&path).await.ok()?;
    let mtime = meta.modified().ok()?;
    if SystemTime::now().duration_since(mtime).ok()? > DEFAULT_TTL {
        return None;
    }
    tokio::fs::read_to_string(&path).await.ok()
}

pub async fn put(url: &str, html: &str) -> Result<()> {
    let dir = cache_dir();
    tokio::fs::create_dir_all(&dir).await?;
    let path = key_path(url);
    tokio::fs::write(&path, html).await?;
    Ok(())
}

pub async fn clear() -> Result<usize> {
    let dir = cache_dir();
    if !dir.exists() {
        return Ok(0);
    }
    let mut count = 0;
    let mut rd = tokio::fs::read_dir(&dir).await?;
    while let Some(entry) = rd.next_entry().await? {
        if entry.file_type().await?.is_file() {
            tokio::fs::remove_file(entry.path()).await?;
            count += 1;
        }
    }
    Ok(count)
}
