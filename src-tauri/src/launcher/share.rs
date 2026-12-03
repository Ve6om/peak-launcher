//! Sharing an instance with a friend.
//!
//! What gets sent is a list: the game and loader versions, the modpack the
//! instance came from (if any) and, for each mod, resource pack and shader,
//! its file name and SHA-1. Content files themselves never travel. Settings
//! (config) files can go along if the sender picks them; see "settings files"
//! below for how those are limited and checked.
//!
//! The friend's Peak never downloads anything the sender points at: it asks
//! Modrinth which files those hashes are and downloads Modrinth's own copies
//! from cdn.modrinth.com, checking each hash. Anything Modrinth doesn't know
//! is left out and listed, and the player sees all of it before anything is
//! installed.

use super::instances::{self, Instance};
use super::modrinth::{self, Kind, Version};
use super::net::{self, Download};
use super::paths::Paths;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

const MAX_FILES: usize = 1000;
const LOADERS: &[&str] = &["vanilla", "fabric", "quilt", "forge", "neoforge"];
const FOLDERS: &[(&str, Kind)] = &[("mods", Kind::Mod), ("resourcepacks", Kind::Resourcepack), ("shaderpacks", Kind::Shader)];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedPack {
    pub id: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub version_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedFile {
    /// e.g. "mods/sodium-0.6.jar"
    pub path: String,
    pub sha1: String,
}

/// What a shared instance is made of.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub name: String,
    pub game_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub pack: Option<SharedPack>,
    #[serde(default)]
    pub files: Vec<SharedFile>,
    /// Settings files the sender chose to include.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configs: Option<ConfigBundle>,
}

/// How an instance differs from the modpack it came from.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackDiff {
    /// Content the player added (file names, "mods/x.jar").
    pub added: Vec<String>,
    /// Content from the pack the player removed or turned off.
    pub removed: Vec<String>,
}

/// The sender's view: what will go along and what can't.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outgoing {
    pub manifest: Manifest,
    /// Content Modrinth doesn't have and the pack doesn't bring, so the
    /// friend won't get it.
    pub left_out: Vec<String>,
    /// Not on Modrinth, but the friend gets it with the modpack.
    pub with_pack: usize,
    /// Downloaded from Modrinth on the friend's side: everything on Modrinth
    /// without a pack, only what the pack doesn't bring with one (with no
    /// record of the pack, every file on Modrinth, as Peak can't tell).
    pub from_modrinth: usize,
    /// Peak knows exactly what the pack installed (so `diff` and the config
    /// states are exact). False for packs installed before Peak kept track,
    /// and for imported ones.
    pub recorded: bool,
    pub diff: Option<PackDiff>,
    /// Settings files that could go along (the pack's own, unchanged ones
    /// aren't listed: the friend gets those with the pack).
    pub configs: Vec<OutgoingConfig>,
    /// Files in the settings folders that can't go along (not plain-text
    /// settings, or too big).
    pub configs_passed_over: usize,
}

/// One file the friend would get, as Modrinth knows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFile {
    pub path: String,
    pub title: String,
    pub version: String,
    pub icon_url: Option<String>,
}

/// The friend's view before installing.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub name: String,
    pub game_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub pack: Option<SharedPack>,
    pub files: Vec<PreviewFile>,
    /// Listed by the sender but not on Modrinth: not installed (unless the
    /// modpack brings them).
    pub skipped: Vec<String>,
    pub configs: Option<ConfigPreview>,
}

// ---------------------------------------------------------------- checks

fn valid_file(f: &SharedFile) -> bool {
    let Some((folder, name)) = f.path.split_once('/') else { return false };
    FOLDERS.iter().any(|(d, _)| *d == folder)
        && !name.is_empty()
        && name.len() <= 160
        && !name.contains(['/', '\\', ':'])
        && !name.starts_with('.')
        && (name.ends_with(".jar") || name.ends_with(".zip"))
        && f.sha1.len() == 40
        && f.sha1.chars().all(|c| c.is_ascii_hexdigit())
}

fn plain(s: &str, max: usize) -> bool {
    !s.is_empty() && s.len() <= max && s.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c))
}

/// Refuse anything that doesn't look like a manifest Peak would make.
fn check(m: &Manifest) -> Result<()> {
    let bad = || Error::msg("This shared instance doesn't look right, so Peak won't install it.");
    if !LOADERS.contains(&m.loader.as_str()) || !plain(&m.game_version, 40) || m.files.len() > MAX_FILES {
        return Err(bad());
    }
    if let Some(v) = &m.loader_version {
        if !plain(v, 80) {
            return Err(bad());
        }
    } else if m.loader != "vanilla" {
        return Err(bad());
    }
    if let Some(p) = &m.pack {
        if !p.id.chars().all(|c| c.is_ascii_alphanumeric() || ":-_".contains(c)) || p.id.is_empty() || p.id.len() > 64 {
            return Err(bad());
        }
        if let Some(v) = &p.version {
            if !plain(v, 64) {
                return Err(bad());
            }
        }
    }
    if m.files.iter().any(|f| !valid_file(f)) {
        return Err(bad());
    }
    if let Some(c) = &m.configs {
        if c.count as usize > MAX_CONFIG_FILES || c.zip.len() > MAX_CONFIG_ZIP * 4 / 3 + 8 {
            return Err(bad());
        }
    }
    Ok(())
}

fn clean_name(name: &str) -> String {
    let n: String = name.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).take(60).collect();
    let n = n.trim();
    if n.is_empty() { "Shared instance".into() } else { n.to_string() }
}

// ---------------------------------------------------------------- Modrinth

async fn by_sha1(hashes: Vec<String>) -> Result<HashMap<String, Version>> {
    let mut out = HashMap::new();
    for chunk in hashes.chunks(500) {
        if chunk.is_empty() {
            continue;
        }
        let found: HashMap<String, Version> = net::client()
            .post("https://api.modrinth.com/v2/version_files")
            .json(&json!({ "hashes": chunk, "algorithm": "sha1" }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        out.extend(found.into_iter().map(|(k, v)| (k.to_ascii_lowercase(), v)));
    }
    Ok(out)
}

/// Modrinth's own copy of a file: on cdn.modrinth.com, with the same SHA-1.
fn official<'a>(v: &'a Version, sha1: &str) -> Option<&'a modrinth::VersionFile> {
    v.files.iter().find(|f| {
        f.hashes.get("sha1").map(|h| h.eq_ignore_ascii_case(sha1)).unwrap_or(false)
            && reqwest::Url::parse(&f.url).ok().map(|u| u.scheme() == "https" && u.host_str() == Some("cdn.modrinth.com")).unwrap_or(false)
    })
}

// ---------------------------------------------------------------- sending

/// What sharing this instance would send, and how it differs from its pack.
pub async fn outgoing(paths: &Paths, inst_id: &str) -> Result<Outgoing> {
    let inst = instances::get(paths, inst_id).await?;
    let mut files = Vec::new();
    for (folder, kind) in FOLDERS {
        for item in modrinth::list(paths, inst_id, *kind).await? {
            if item.enabled {
                files.push(SharedFile { path: format!("{folder}/{}", item.file_name), sha1: item.sha1.to_ascii_lowercase() });
            }
        }
    }
    let pack = inst.pack.as_ref().and_then(|p| {
        p.project_id.clone().map(|id| SharedPack { id, name: Some(p.name.clone()), version: p.version_id.clone(), version_name: Some(p.version_number.clone()) })
    });
    // What the pack installed, if Peak noted it for this very version.
    let record = match &pack {
        Some(p) => super::packfiles::load(paths, inst_id).await.filter(|r| r.version_id == p.version),
        None => None,
    };
    let from_pack = |f: &SharedFile| record.as_ref().map(|r| r.files.get(&f.path) == Some(&f.sha1)).unwrap_or(false);
    // Files the pack's author only allows from CurseForge, downloaded by hand.
    let manual: std::collections::HashSet<String> = if pack.is_some() {
        super::manual::load(paths, inst_id).await.unwrap_or_default().into_iter().map(|m| format!("{}/{}", m.folder, m.file_name)).collect()
    } else {
        Default::default()
    };

    // Everything is listed (so the friend's copy matches, see `finish`), but
    // only what Modrinth has will be downloaded.
    let found = by_sha1(files.iter().map(|f| f.sha1.clone()).collect()).await?;
    let mut left_out = Vec::new();
    let mut with_pack = 0;
    let mut from_modrinth = 0;
    for f in &files {
        if found.get(&f.sha1).and_then(|v| official(v, &f.sha1)).is_some() {
            if !from_pack(f) {
                from_modrinth += 1;
            }
            continue;
        }
        if from_pack(f) || manual.contains(&f.path) {
            with_pack += 1;
        } else {
            left_out.push(f.path.clone());
        }
    }
    let diff = record.as_ref().map(|r| {
        let now: std::collections::HashSet<&str> = files.iter().map(|f| f.path.as_str()).collect();
        let content = |p: &str| FOLDERS.iter().any(|(d, _)| p.starts_with(&format!("{d}/")));
        PackDiff {
            added: files.iter().filter(|f| !r.files.contains_key(&f.path) && !manual.contains(&f.path)).map(|f| f.path.clone()).collect(),
            removed: r.files.keys().filter(|p| content(p) && !now.contains(p.as_str())).cloned().collect(),
        }
    });

    let game = instances::game_dir(paths, inst_id);
    let rec = record.clone();
    let (configs, configs_passed_over) = tokio::task::spawn_blocking(move || outgoing_configs(&game, rec.as_ref())).await.map_err(|e| Error::msg(e.to_string()))?;

    let manifest = Manifest {
        name: inst.name.clone(),
        game_version: inst.game_version.clone(),
        loader: inst.loader.clone(),
        loader_version: inst.loader_version.clone(),
        pack,
        files: files.into_iter().take(MAX_FILES).collect(),
        configs: None,
    };
    check(&manifest)?;
    Ok(Outgoing { manifest, left_out, with_pack, from_modrinth, recorded: record.is_some(), diff, configs, configs_passed_over })
}

// ---------------------------------------------------------------- settings files
//
// Settings (config) files can go along too, if the sender ticks them. Only
// plain-text settings files in config/, defaultconfigs/ and shader settings
// (shaderpacks/*.txt): no scripts, no jars, nothing that runs. They travel
// as a small zip inside the invite. The friend's Peak checks every entry
// again, shows them all, and writes them only if the friend says yes.

/// Packed size limit (the invite has to fit in one database row).
pub const MAX_CONFIG_ZIP: usize = 1_000_000;
const MAX_CONFIG_FILE: u64 = 512 * 1024;
const MAX_CONFIG_TOTAL: u64 = 16 * 1024 * 1024;
const MAX_CONFIG_FILES: usize = 3000;
const CONFIG_EXT: &[&str] = &["json", "json5", "jsonc", "toml", "cfg", "conf", "properties", "txt", "yml", "yaml", "snbt", "ini"];

/// Settings files sent along with a shared instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigBundle {
    pub count: u32,
    /// Unpacked size.
    pub bytes: u64,
    /// The files, zipped then base64.
    pub zip: String,
}

/// A settings file the sender could include.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingConfig {
    pub path: String,
    pub size: u64,
    /// "changed": the pack has it but the player changed it. "new": not from
    /// the pack (made by a mod, or added by the player). "unknown": Peak has
    /// no record of what the pack installed.
    pub state: &'static str,
    /// Looks like it holds a password, token or key: left unticked.
    pub secret: bool,
}

/// What the friend is shown about the settings before saying yes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPreview {
    pub files: Vec<ConfigPreviewFile>,
    pub bytes: u64,
    /// Files that mention web addresses (outside comments), with the hosts.
    pub links: Vec<ConfigLink>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPreviewFile {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigLink {
    pub path: String,
    pub hosts: Vec<String>,
}

/// A path a settings file may have: config/..., defaultconfigs/... or
/// shaderpacks/<name>.txt, plain names only, a settings file extension.
pub fn valid_config_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 240 {
        return false;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let ok_place = match parts[0] {
        "config" | "defaultconfigs" => (2..=8).contains(&parts.len()),
        "shaderpacks" => parts.len() == 2 && parts[1].to_ascii_lowercase().ends_with(".txt"),
        _ => false,
    };
    if !ok_place {
        return false;
    }
    let seg_ok = |s: &str| {
        !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && !s.starts_with('.') && !s.ends_with('.') && !s.ends_with(' ') && !s.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
    };
    if !parts.iter().all(|s| seg_ok(s)) {
        return false;
    }
    let name = parts[parts.len() - 1];
    match name.rsplit_once('.') {
        Some((stem, ext)) => !stem.is_empty() && CONFIG_EXT.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// Plain text: UTF-8 with no NUL bytes.
fn as_text(bytes: &[u8]) -> Option<&str> {
    let s = std::str::from_utf8(bytes).ok()?;
    (!s.contains('\0')).then_some(s)
}

fn is_comment(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with('#') || t.starts_with("//") || t.starts_with(';') || t.starts_with('!') || t.starts_with("/*") || t.starts_with('*')
}

/// Does this look like it holds a password, token, API key or webhook?
pub fn looks_secret(text: &str) -> bool {
    const KEYS: &[&str] = &["apikey", "api_key", "api-key", "token", "secret", "password", "passwd", "webhook", "session", "bearer", "credential", "authkey", "auth_key"];
    for line in text.lines() {
        if is_comment(line) {
            continue;
        }
        let l = line.to_ascii_lowercase();
        if l.contains("discord.com/api/webhooks") || l.contains("discordapp.com/api/webhooks") {
            return true;
        }
        let Some(key_at) = KEYS.iter().filter_map(|k| l.find(k)).min() else { continue };
        // The value after the key: "key": "value", key = value, key: value.
        let rest = &line[key_at..];
        let Some(sep) = rest.find([':', '=']) else { continue };
        let value: String = rest[sep + 1..]
            .trim_start_matches([' ', '\t', '"', '\''])
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || "-_.+/".contains(*c))
            .collect();
        // Long, mixed strings look like keys; "true", "5" or "" don't.
        if value.len() >= 16 && value.chars().any(|c| c.is_ascii_digit()) && value.chars().any(|c| c.is_ascii_alphabetic()) {
            return true;
        }
    }
    false
}

/// Web hosts a file mentions outside comments.
pub fn mentioned_hosts(text: &str) -> Vec<String> {
    let mut hosts = std::collections::BTreeSet::new();
    for line in text.lines().filter(|l| !is_comment(l)) {
        let mut rest = line;
        while let Some(i) = rest.find("://") {
            let scheme_ok = rest[..i].to_ascii_lowercase().ends_with("http") || rest[..i].to_ascii_lowercase().ends_with("https") || rest[..i].to_ascii_lowercase().ends_with("ws") || rest[..i].to_ascii_lowercase().ends_with("wss");
            let after = &rest[i + 3..];
            if scheme_ok {
                let host: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || ".-".contains(*c)).collect::<String>().to_ascii_lowercase();
                if host.contains('.') && hosts.len() < 20 {
                    hosts.insert(host);
                }
            }
            rest = after;
        }
    }
    hosts.into_iter().collect()
}

/// Every settings file in the instance that could go along. Returns the
/// offerable files and how many others were passed over (not text, too big,
/// or not a settings file).
fn local_configs(game: &std::path::Path) -> (Vec<(String, std::path::PathBuf, u64)>, usize) {
    let mut found = Vec::new();
    for folder in ["config", "defaultconfigs"] {
        super::packfiles::walk(game, &game.join(folder), 0, &mut found);
    }
    if let Ok(rd) = std::fs::read_dir(game.join("shaderpacks")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if e.file_type().map(|t| t.is_file()).unwrap_or(false) && name.to_ascii_lowercase().ends_with(".txt") {
                found.push((format!("shaderpacks/{name}"), e.path()));
            }
        }
    }
    let mut ok = Vec::new();
    let mut passed = 0;
    for (rel, abs) in found {
        let size = std::fs::metadata(&abs).map(|m| m.len()).unwrap_or(u64::MAX);
        if valid_config_path(&rel) && size <= MAX_CONFIG_FILE {
            ok.push((rel, abs, size));
        } else {
            passed += 1;
        }
    }
    ok.sort_by(|a, b| a.0.cmp(&b.0));
    (ok, passed)
}

/// Which settings files differ from what the pack installed, and which look secret.
fn outgoing_configs(game: &std::path::Path, record: Option<&super::packfiles::PackFiles>) -> (Vec<OutgoingConfig>, usize) {
    let (files, mut passed) = local_configs(game);
    let mut out = Vec::new();
    for (rel, abs, size) in files {
        let Ok(bytes) = std::fs::read(&abs) else { continue };
        let Some(text) = as_text(&bytes) else {
            passed += 1;
            continue;
        };
        let state = match record {
            None => "unknown",
            Some(r) => match r.files.get(&rel) {
                None => "new",
                Some(h) if *h == super::packfiles::sha1_sync(&abs).unwrap_or_default() => continue,
                Some(_) => "changed",
            },
        };
        out.push(OutgoingConfig { path: rel, size, state, secret: looks_secret(text) });
    }
    (out, passed)
}

/// Zip the settings files the sender picked.
pub async fn bundle(paths: &Paths, inst_id: &str, picked: Vec<String>) -> Result<Option<ConfigBundle>> {
    use base64::Engine;
    use std::io::Write;
    if picked.is_empty() {
        return Ok(None);
    }
    if picked.len() > MAX_CONFIG_FILES {
        return Err(Error::msg(format!("That's a lot of settings files. Pick up to {MAX_CONFIG_FILES}.")));
    }
    let game = instances::game_dir(paths, inst_id);
    tokio::task::spawn_blocking(move || -> Result<Option<ConfigBundle>> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut seen = std::collections::HashSet::new();
        let mut bytes_total = 0u64;
        for rel in &picked {
            if !valid_config_path(rel) || !seen.insert(rel.clone()) {
                return Err(Error::msg(format!("{rel} can't be shared.")));
            }
            let abs = rel.split('/').fold(game.clone(), |p, s| p.join(s));
            let meta = std::fs::symlink_metadata(&abs)?;
            // Only files really inside the instance (no folder links leading out).
            let inside = match (abs.canonicalize(), game.canonicalize()) {
                (Ok(a), Ok(g)) => a.starts_with(g),
                _ => false,
            };
            if !inside || !meta.is_file() || meta.len() > MAX_CONFIG_FILE {
                return Err(Error::msg(format!("{rel} can't be shared.")));
            }
            let data = std::fs::read(&abs)?;
            if as_text(&data).is_none() {
                return Err(Error::msg(format!("{rel} isn't a text file, so it can't be shared.")));
            }
            bytes_total += data.len() as u64;
            zip.start_file(rel.as_str(), opts)?;
            zip.write_all(&data)?;
        }
        if bytes_total > MAX_CONFIG_TOTAL {
            return Err(Error::msg("Those settings files are too big to send together. Untick some."));
        }
        let packed = zip.finish()?.into_inner();
        if packed.len() > MAX_CONFIG_ZIP {
            return Err(Error::msg(format!(
                "Those settings files are too big to send together ({:.1} MB packed, the limit is 1 MB). Untick some.",
                packed.len() as f64 / 1_000_000.0
            )));
        }
        Ok(Some(ConfigBundle { count: picked.len() as u32, bytes: bytes_total, zip: base64::engine::general_purpose::STANDARD.encode(packed) }))
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))?
}

/// Unpack and check a received bundle: every entry a settings file in an
/// allowed place, text only, within the limits. Anything off and none of it
/// is used.
pub fn read_bundle(b: &ConfigBundle) -> Result<Vec<(String, String)>> {
    use base64::Engine;
    use std::io::Read;
    let bad = || Error::msg("The settings files in this shared instance don't look right, so Peak won't install it.");
    if b.zip.len() > MAX_CONFIG_ZIP * 4 / 3 + 8 || b.count as usize > MAX_CONFIG_FILES {
        return Err(bad());
    }
    let raw = base64::engine::general_purpose::STANDARD.decode(b.zip.as_bytes()).map_err(|_| bad())?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(raw)).map_err(|_| bad())?;
    if zip.len() > MAX_CONFIG_FILES {
        return Err(bad());
    }
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|_| bad())?;
        let name = entry.name().to_string();
        if entry.is_dir() {
            continue;
        }
        if !valid_config_path(&name) || !seen.insert(name.to_ascii_lowercase()) {
            return Err(bad());
        }
        let mut data = Vec::new();
        // Read at most one byte past the limit, whatever the zip claims.
        entry.take(MAX_CONFIG_FILE + 1).read_to_end(&mut data).map_err(|_| bad())?;
        total += data.len() as u64;
        if data.len() as u64 > MAX_CONFIG_FILE || total > MAX_CONFIG_TOTAL {
            return Err(bad());
        }
        let text = as_text(&data).ok_or_else(bad)?.to_string();
        out.push((name, text));
    }
    Ok(out)
}

fn config_preview(b: &ConfigBundle) -> Result<ConfigPreview> {
    let files = read_bundle(b)?;
    let links = files
        .iter()
        .filter_map(|(path, text)| {
            let hosts = mentioned_hosts(text);
            (!hosts.is_empty()).then(|| ConfigLink { path: path.clone(), hosts })
        })
        .collect();
    Ok(ConfigPreview {
        bytes: files.iter().map(|(_, t)| t.len() as u64).sum(),
        files: files.into_iter().map(|(path, text)| ConfigPreviewFile { path, size: text.len() as u64 }).collect(),
        links,
    })
}

/// Write a friend's settings files into the new instance (after the pack,
/// so they win over the pack's own).
pub async fn apply_configs(paths: &Paths, inst: &Instance, m: &Manifest) -> Result<()> {
    let Some(b) = &m.configs else { return Ok(()) };
    let files = read_bundle(b)?;
    let game = instances::game_dir(paths, &inst.id);
    tokio::task::spawn_blocking(move || -> Result<()> {
        for (rel, text) in files {
            let target = rel.split('/').fold(game.clone(), |p, s| p.join(s));
            // Never write through a link that points out of the instance.
            let mut at = game.clone();
            for seg in rel.split('/') {
                at = at.join(seg);
                if std::fs::symlink_metadata(&at).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                    return Err(Error::msg(format!("{rel} is a link, so Peak didn't write it.")));
                }
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&target, text)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))?
}

// ---------------------------------------------------------------- receiving

/// Everything the player is shown before saying yes, straight from Modrinth.
pub async fn preview(m: &Manifest) -> Result<Preview> {
    check(m)?;
    let found = by_sha1(m.files.iter().map(|f| f.sha1.to_ascii_lowercase()).collect()).await?;
    let mut ok = Vec::new();
    let mut skipped = Vec::new();
    for f in &m.files {
        match found.get(&f.sha1.to_ascii_lowercase()) {
            Some(v) if official(v, &f.sha1).is_some() => ok.push((f, v)),
            _ => skipped.push(f.path.clone()),
        }
    }
    let ids: Vec<&String> = ok.iter().map(|(_, v)| &v.project_id).collect::<std::collections::HashSet<_>>().into_iter().collect();
    let projects = modrinth::projects_by_id(&ids).await.unwrap_or_default();
    let mut files: Vec<PreviewFile> = ok
        .into_iter()
        .map(|(f, v)| {
            let p = projects.get(&v.project_id);
            PreviewFile {
                path: f.path.clone(),
                title: p.map(|p| p.title.clone()).unwrap_or_else(|| v.name.clone()),
                version: v.version_number.clone(),
                icon_url: p.and_then(|p| p.icon_url.clone()),
            }
        })
        .collect();
    files.sort_by(|a, b| a.path.split('/').next().cmp(&b.path.split('/').next()).then(a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    Ok(Preview {
        name: clean_name(&m.name),
        game_version: m.game_version.clone(),
        loader: m.loader.clone(),
        loader_version: m.loader_version.clone(),
        pack: m.pack.clone(),
        files,
        skipped,
        configs: m.configs.as_ref().map(config_preview).transpose()?,
    })
}

/// The downloads for a shared instance: Modrinth's copies only, checked by hash.
pub async fn downloads(paths: &Paths, inst: &Instance, m: &Manifest) -> Result<Vec<Download>> {
    check(m)?;
    let found = by_sha1(m.files.iter().map(|f| f.sha1.to_ascii_lowercase()).collect()).await?;
    let game = instances::game_dir(paths, &inst.id);
    let mut out = Vec::new();
    for f in &m.files {
        let Some(file) = found.get(&f.sha1.to_ascii_lowercase()).and_then(|v| official(v, &f.sha1)) else { continue };
        let (folder, name) = f.path.split_once('/').expect("checked");
        out.push(Download::new(file.url.clone(), game.join(folder).join(name), Some(f.sha1.to_ascii_lowercase()), Some(file.size)));
    }
    Ok(out)
}

/// After a shared modpack installs: turn off (never delete) mods the friend
/// doesn't have, so both copies match, then the shared extras download.
pub async fn finish(paths: &Paths, inst: &Instance, m: &Manifest) -> Result<()> {
    if m.files.is_empty() {
        return Ok(());
    }
    let keep: std::collections::HashSet<&str> = m.files.iter().map(|f| f.path.as_str()).collect();
    let dir = instances::game_dir(paths, &inst.id).join("mods");
    if let Ok(mut rd) = tokio::fs::read_dir(&dir).await {
        while let Some(e) = rd.next_entry().await? {
            let name = e.file_name().to_string_lossy().to_string();
            if name.ends_with(".jar") && !keep.contains(format!("mods/{name}").as_str()) {
                let _ = tokio::fs::rename(e.path(), dir.join(format!("{name}.disabled"))).await;
            }
        }
    }
    Ok(())
}

/// A new, empty instance for a shared one without a modpack.
pub async fn create(paths: &Paths, m: &Manifest) -> Result<Instance> {
    check(m)?;
    instances::create(paths, &clean_name(&m.name), &m.game_version, &m.loader, m.loader_version.clone()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(files: Vec<(&str, &str)>) -> Manifest {
        Manifest {
            name: "Test".into(),
            game_version: "1.21.4".into(),
            loader: "fabric".into(),
            loader_version: Some("0.16.9".into()),
            pack: None,
            files: files.into_iter().map(|(p, h)| SharedFile { path: p.into(), sha1: h.into() }).collect(),
            configs: None,
        }
    }

    #[test]
    fn only_content_files_in_content_folders() {
        let h = "a".repeat(40);
        assert!(check(&m(vec![("mods/sodium.jar", &h), ("resourcepacks/x.zip", &h)])).is_ok());
        for bad in ["config/evil.jar", "mods/../evil.jar", "mods/a/b.jar", "mods/evil.exe", "mods/.hidden.jar", "../../x.jar", "mods\\x.jar", "mods/C:x.jar"] {
            assert!(check(&m(vec![(bad, &h)])).is_err(), "{bad}");
        }
        assert!(check(&m(vec![("mods/x.jar", "nothex")])).is_err());
    }

    #[test]
    fn versions_and_loaders_are_plain() {
        let mut x = m(vec![]);
        x.loader = "custom".into();
        assert!(check(&x).is_err());
        let mut x = m(vec![]);
        x.loader_version = Some("0.16/../../x".into());
        assert!(check(&x).is_err());
        let mut x = m(vec![]);
        x.game_version = "1.21 && evil".into();
        assert!(check(&x).is_err());
        assert_eq!(clean_name("  a/b\\c:<d>  "), "abcd");
    }

    #[test]
    fn only_plain_settings_files_can_travel() {
        for ok in ["config/sodium-options.json", "config/jei/jei-client.toml", "defaultconfigs/ftbchunks-world.snbt", "shaderpacks/BSL_v8.4.zip.txt", "config/a/b/c.properties"] {
            assert!(valid_config_path(ok), "{ok}");
        }
        for bad in [
            "config/x.js", "config/x.jar", "kubejs/server_scripts/x.json", "config/../mods/x.json", "config/.hidden.json", "config/a\\b.json",
            "config/C:x.json", "config", "config/", "shaderpacks/a/b.txt", "shaderpacks/x.zip", "options.txt", "config/x.zs", "config/x", "/config/x.json",
            "config/x.json.", "config/ x.json/y.json ",
        ] {
            assert!(!valid_config_path(bad), "{bad}");
        }
    }

    #[test]
    fn spots_keys_and_web_addresses() {
        assert!(looks_secret("{\n  \"apiKey\": \"3f9c2b7e-1a4d-4c8e-9b2f-7d6e5a4b3c21\"\n}"));
        assert!(looks_secret("webhook = https://discord.com/api/webhooks/123/abc"));
        assert!(looks_secret("token=ghp_abc123def456ghi789"));
        assert!(!looks_secret("# put your api_key = 1234567890abcdefgh here\nenabled=true"));
        assert!(!looks_secret("{\"tokens\": 5, \"showTokenCount\": true}"));
        assert!(!looks_secret("renderDistance=12"));
        assert_eq!(mentioned_hosts("# see https://wiki.example.org\nurl=\"https://skins.example.com/x\"\nother=http://a.b.net:8080/y"), vec!["a.b.net", "skins.example.com"]);
    }

    #[test]
    fn bundles_round_trip_and_bad_ones_are_refused() {
        use base64::Engine;
        use std::io::Write;
        let make = |entries: &[(&str, &[u8])]| {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, data) in entries {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(data).unwrap();
            }
            ConfigBundle { count: entries.len() as u32, bytes: 0, zip: base64::engine::general_purpose::STANDARD.encode(zip.finish().unwrap().into_inner()) }
        };
        let good = make(&[("config/a.json", b"{\"x\":1}"), ("shaderpacks/s.zip.txt", b"SHADOW=true")]);
        let files = read_bundle(&good).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], ("config/a.json".to_string(), "{\"x\":1}".to_string()));
        assert!(read_bundle(&make(&[("config/../../evil.json", b"{}")])).is_err());
        assert!(read_bundle(&make(&[("mods/evil.jar", b"PK")])).is_err());
        assert!(read_bundle(&make(&[("config/bin.json", b"\x00\x01\x02")])).is_err());
        assert!(read_bundle(&make(&[("config/a.json", b"1"), ("config/A.json", b"2")])).is_err());
        let big = vec![b'a'; (MAX_CONFIG_FILE + 1) as usize];
        assert!(read_bundle(&make(&[("config/big.txt", &big)])).is_err());
        assert!(read_bundle(&ConfigBundle { count: 1, bytes: 0, zip: "not base64!".into() }).is_err());
    }
}
