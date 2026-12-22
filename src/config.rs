use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde::Deserialize;

/// Where everything lives. Only `config` is edited by hand.
#[derive(Clone, Debug)]
pub struct Paths {
    pub config: PathBuf,
    pub session: PathBuf,
    pub peers: PathBuf,
    pub media_dir: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self> {
        let config = base("XDG_CONFIG_HOME", ".config")?;
        let data = base("XDG_DATA_HOME", ".local/share")?;
        let cache = base("XDG_CACHE_HOME", ".cache")?;
        Ok(Self {
            config: config.join("config.toml"),
            session: data.join("session.json"),
            peers: cache.join("peers.json"),
            media_dir: cache.join("media"),
        })
    }
}

fn base(xdg: &str, fallback: &str) -> Result<PathBuf> {
    let xdg = std::env::var_os(xdg).map(PathBuf::from).filter(|p| p.is_absolute());
    let dir = match xdg {
        Some(dir) => dir,
        None => PathBuf::from(std::env::var_os("HOME").context("не задано HOME")?).join(fallback),
    };
    Ok(dir.join("tg-mcp"))
}

#[derive(Clone, Deserialize)]
pub struct Config {
    pub api_id: i32,
    pub api_hash: String,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).with_context(|| {
            format!(
                "немає конфігу {}: впишіть туди api_id та api_hash з https://my.telegram.org",
                path.display()
            )
        })?;
        // The full TOML error quotes the offending line, which may hold api_hash.
        let config: Self = toml::from_str(&text)
            .map_err(|e| anyhow::anyhow!("помилка в {}: {}", path.display(), e.message()))?;
        if config.api_id <= 0 || config.api_hash.trim().is_empty() {
            bail!(
                "у {} не заповнено api_id та api_hash; отримайте їх на https://my.telegram.org",
                path.display()
            );
        }
        Ok(config)
    }
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;
