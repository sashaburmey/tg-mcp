//! The Telegram session is a JSON file written only by `tg-mcp login`. Servers just read it,
//! so any number of them can run at once. Known chats are cached separately in `peers.json`.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use grammers_session::storages::MemorySession;
use grammers_session::types::{DcOption, PeerId, PeerInfo};
use grammers_session::{Session as _, SessionData};
use serde::{Deserialize, Serialize};

use crate::config::Paths;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct StoredAuth {
    version: u32,
    home_dc: i32,
    dc_options: Vec<DcOption>,
}

pub fn load(paths: &Paths) -> Result<MemorySession> {
    let text = match fs::read(&paths.session) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            bail!("вхід у Telegram не виконано: запустіть у терміналі `tg-mcp login`")
        }
        Err(e) => {
            return Err(e)
                .with_context(|| format!("не вдалося прочитати {}", paths.session.display()));
        }
    };
    let stored: StoredAuth = serde_json::from_slice(&text)
        .ok()
        .filter(|s: &StoredAuth| s.version == VERSION)
        .context("файл сесії пошкоджений: запустіть у терміналі `tg-mcp login`")?;

    let mut data = SessionData { home_dc: stored.home_dc, ..Default::default() };
    data.dc_options.extend(stored.dc_options.into_iter().map(|dc| (dc.id, dc)));
    data.peer_infos.extend(load_peers(&paths.peers).into_iter().map(|p| (p.id(), p)));
    Ok(MemorySession::from(data))
}

pub fn save_auth(session: &MemorySession, path: &Path) -> Result<()> {
    let mut dc_options = Vec::new();
    for dc in 1..=5 {
        dc_options.extend(session.dc_option(dc)?);
    }
    let stored = StoredAuth { version: VERSION, home_dc: session.home_dc_id()?, dc_options };
    write_private(path, &serde_json::to_vec(&stored)?)
}

/// Saves a fresh login. Cached chats go away: their access hashes belong to the old account.
pub fn save_login(session: &MemorySession, paths: &Paths) -> Result<()> {
    save_auth(session, &paths.session)?;
    match fs::remove_file(&paths.peers) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("не вдалося видалити {}", paths.peers.display()))
        }
        _ => Ok(()),
    }
}

/// The cache is only an optimisation, so a missing or broken file is just empty.
pub fn load_peers(path: &Path) -> Vec<PeerInfo> {
    fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

pub fn save_peers(peers: &[PeerInfo], path: &Path) -> Result<()> {
    write_private(path, &serde_json::to_vec(peers)?)
}

pub fn create_private_dir(dir: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .with_context(|| format!("не вдалося створити {}", dir.display()))
}

/// Atomic replace through a fresh 0600 file, so readers never see a partial or public one.
fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("шлях без папки")?;
    create_private_dir(dir)?;
    let name = path.file_name().context("шлях без імені")?.to_string_lossy();
    let tmp = dir.join(format!(".{name}.{}", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let write = || -> std::io::Result<()> {
        let mut file =
            fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&tmp);
        anyhow::Error::new(e).context(format!("не вдалося записати {}", path.display()))
    })
}

/// Stable numeric key for a peer (`-100…` for channels), as shown to the user.
pub fn dialog_id(id: PeerId) -> i64 {
    id.bot_api_dialog_id_unchecked()
}

#[cfg(test)]
#[path = "session_tests.rs"]
pub mod tests;
