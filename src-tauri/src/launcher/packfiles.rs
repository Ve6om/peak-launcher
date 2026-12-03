//! What a modpack put into an instance.
//!
//! Right after a pack installs (or changes version), Peak notes the SHA-1 of
//! every mod, resource pack, shader and settings file it put down. Later that
//! tells the player's own changes apart from the pack's: mods they added or
//! removed, and settings files they changed. Sharing uses it so only what's
//! really different goes along.

use super::paths::Paths;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

const FILE: &str = "pack-files.json";
/// Folders the record covers (inside the game folder).
pub const TRACKED: &[&str] = &["mods", "resourcepacks", "shaderpacks", "config", "defaultconfigs"];
const MAX_FILES: usize = 20_000;
const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackFiles {
    /// The pack version these files belong to.
    pub version_id: Option<String>,
    /// Path inside the game folder ("config/sodium-options.json") -> SHA-1.
    pub files: BTreeMap<String, String>,
}

fn record_file(paths: &Paths, id: &str) -> PathBuf {
    paths.instance(id).join(FILE)
}

pub fn sha1_sync(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Every regular file under `dir` (no symlinks), as paths relative to `game`
/// with forward slashes.
pub fn walk(game: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let p = e.path();
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk(game, &p, depth + 1, out);
        } else if ft.is_file() {
            if let Ok(rel) = p.strip_prefix(game) {
                let rel = rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect::<Vec<_>>().join("/");
                out.push((rel, p));
            }
        }
        if out.len() >= MAX_FILES {
            return;
        }
    }
}

fn snapshot(game: &Path) -> BTreeMap<String, String> {
    let mut found = Vec::new();
    for folder in TRACKED {
        walk(game, &game.join(folder), 0, &mut found);
    }
    found.into_iter().filter_map(|(rel, abs)| sha1_sync(&abs).ok().map(|h| (rel, h))).collect()
}

/// Note what the pack just installed.
pub async fn record(paths: &Paths, id: &str, version_id: Option<String>) -> Result<()> {
    let game = super::instances::game_dir(paths, id);
    let files = tokio::task::spawn_blocking(move || snapshot(&game)).await.map_err(|e| Error::msg(e.to_string()))?;
    let body = serde_json::to_vec(&PackFiles { version_id, files })?;
    tokio::fs::write(record_file(paths, id), body).await?;
    Ok(())
}

/// The record, if this instance has one (packs installed before Peak kept
/// one, and instances that aren't packs, don't).
pub async fn load(paths: &Paths, id: &str) -> Option<PackFiles> {
    let raw = tokio::fs::read(record_file(paths, id)).await.ok()?;
    serde_json::from_slice(&raw).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_covers_tracked_folders_only() {
        let dir = std::env::temp_dir().join(format!("peak-packfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("config/jei")).unwrap();
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        std::fs::create_dir_all(dir.join("saves/w")).unwrap();
        std::fs::write(dir.join("config/jei/jei.toml"), "a=1").unwrap();
        std::fs::write(dir.join("mods/x.jar"), "jar").unwrap();
        std::fs::write(dir.join("saves/w/level.dat"), "w").unwrap();
        std::fs::write(dir.join("options.txt"), "o").unwrap();
        let s = snapshot(&dir);
        assert_eq!(s.keys().cloned().collect::<Vec<_>>(), vec!["config/jei/jei.toml".to_string(), "mods/x.jar".to_string()]);
        assert_eq!(s["mods/x.jar"], sha1_sync(&dir.join("mods/x.jar")).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
