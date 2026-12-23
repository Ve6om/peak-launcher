//! Protected play: start the game so mods can only reach what it needs.
//!
//! On Windows the game runs in a Windows "AppContainer": an isolated identity
//! that, by default, can't open anything in the player's user folder. Peak
//! then grants that identity access to just the folders the game needs:
//!
//! - the instance's game folder, and a separate home and temp folder for
//!   mods to keep their own files in (read and write);
//! - the game's libraries, versions, assets and Java (read only);
//! - any extra folders the player chose to allow.
//!
//! Everything else in the user's profile (browser data, Discord, documents,
//! other launchers, Peak's own accounts file) stays out of reach. The network,
//! sound, graphics and input work as normal.
//!
//! Grants are recorded in `protection/grants.json` so they can be taken back
//! when protected play is switched off.
//!
//! macOS and Linux aren't supported yet: `available()` says so and the game
//! runs as normal there.

use super::paths::Paths;
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What a protected game may open.
#[derive(Debug, Clone, Default)]
pub struct Access {
    pub read: Vec<PathBuf>,
    pub write: Vec<PathBuf>,
    /// The internet and the home network (servers, sign-in, mod downloads).
    pub network: bool,
}

/// A folder the player allowed protected games to use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtraFolder {
    pub path: String,
    /// Mods may change files there too (otherwise only read them).
    pub write: bool,
}

/// Where protected games keep their own files.
pub fn data_dir(paths: &Paths) -> PathBuf {
    paths.root.join("protection")
}

/// A home folder for mods that save things "in the user's home". Each
/// instance has its own, so a mod in one protected instance can't leave
/// anything behind for another to pick up.
pub fn home_dir(paths: &Paths, id: &str) -> PathBuf {
    data_dir(paths).join("home").join(id)
}

pub fn temp_dir(paths: &Paths, id: &str) -> PathBuf {
    data_dir(paths).join("temp").join(id)
}

fn reports_dir(paths: &Paths) -> PathBuf {
    data_dir(paths).join("reports")
}

fn grants_file(paths: &Paths) -> PathBuf {
    data_dir(paths).join("grants.json")
}

/// Whether protected play works on this computer, or why not.
pub fn available() -> std::result::Result<(), String> {
    if cfg!(windows) {
        return Ok(());
    }
    #[cfg(unix)]
    {
        unix::check()
    }
    #[cfg(not(unix))]
    {
        Err("Protected play isn't available on this system.".into())
    }
}

/// Where people keep their own things on Linux and macOS. A protected game
/// sees none of it (its own folders are put back on top).
pub fn private_places(home: Option<&Path>, mac: bool) -> Vec<PathBuf> {
    let mut places: Vec<PathBuf> = if mac {
        ["/Users", "/Volumes"].iter().map(PathBuf::from).collect()
    } else {
        // Homes, removable drives, and the per-user runtime folder (keyring,
        // session bus, other apps' sockets).
        ["/home", "/root", "/media", "/mnt", "/run/media", "/run/user"].iter().map(PathBuf::from).collect()
    };
    if let Some(home) = home {
        if !places.iter().any(|p| home.starts_with(p)) {
            places.push(home.to_path_buf());
        }
    }
    places
}

/// bubblewrap's arguments for a protected game on Linux: the system is
/// read only, personal places are swapped for empty folders, and the game's
/// own folders are put back (writable where it may change things).
/// `desktop` is what the game needs to show a window and play sound (the X11
/// and Wayland sockets, the sound server); those are put back read only.
#[cfg_attr(windows, allow(dead_code))]
pub fn bwrap_args(access: &Access, hidden: &[PathBuf], exists: impl Fn(&Path) -> bool, desktop: &[PathBuf], cwd: &Path, program: &Path, args: &[String]) -> Vec<String> {
    let s = |p: &Path| p.to_string_lossy().into_owned();
    let mut a: Vec<String> = [
        "--die-with-parent",
        "--new-session",
        "--unshare-pid",
        "--unshare-uts",
        "--unshare-cgroup-try",
        "--ro-bind",
        "/",
        "/",
        "--dev-bind",
        "/dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
    ]
    .iter()
    .map(|x| x.to_string())
    .collect();
    for h in hidden.iter().filter(|h| exists(h)) {
        a.extend(["--tmpfs".into(), s(h)]);
    }
    for d in desktop {
        a.extend(["--ro-bind-try".into(), s(d), s(d)]);
    }
    // Outer folders first, so a writable folder inside a read-only one stays writable.
    let mut binds: Vec<(&PathBuf, bool)> = access.read.iter().map(|p| (p, false)).chain(access.write.iter().map(|p| (p, true))).collect();
    binds.sort_by_key(|(p, _)| p.components().count());
    for (p, write) in binds {
        a.extend([if write { "--bind-try" } else { "--ro-bind-try" }.into(), s(p), s(p)]);
    }
    if !access.network {
        a.push("--unshare-net".into());
    }
    a.extend(["--chdir".into(), s(cwd), "--".into(), s(program)]);
    a.extend(args.iter().cloned());
    a
}

/// The sandbox profile for a protected game on macOS: nothing written
/// outside its own folders, personal places unreadable apart from those
/// folders, and (when offline) no network.
#[cfg_attr(windows, allow(dead_code))]
pub fn macos_profile(access: &Access, hidden: &[PathBuf]) -> String {
    let q = |p: &Path| format!("(subpath \"{}\")", p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""));
    let list = |ps: &[PathBuf]| ps.iter().map(|p| q(p)).collect::<Vec<_>>().join(" ");
    let mut s = String::from("(version 1)\n(allow default)\n");
    // Written nowhere but the system's own scratch places...
    s += "(deny file-write*)\n";
    s += "(allow file-write* (subpath \"/private/var/folders\") (subpath \"/private/tmp\") (subpath \"/dev\"))\n";
    // ...and personal places can't be read. Names and sizes still can,
    // which Java needs to find its way to the game's folders.
    if !hidden.is_empty() {
        s += &format!("(deny file-read* {})\n", list(hidden));
    }
    s += "(allow file-read-metadata)\n";
    // Later rules win: the game's own folders come back.
    if !access.read.is_empty() {
        s += &format!("(allow file-read* {})\n", list(&access.read));
    }
    if !access.write.is_empty() {
        s += &format!("(allow file-read* file-write* {})\n", list(&access.write));
    }
    if !access.network {
        s += "(deny network-outbound (remote ip \"*:*\"))\n(deny network-inbound (local ip \"*:*\"))\n";
    }
    s
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub available: bool,
    /// Why it isn't available here.
    pub note: Option<String>,
    /// Folders protected play has been given access to.
    pub folders: usize,
    /// The one-time OK from Windows is still needed.
    pub needs_setup: bool,
    /// Peak has that OK (so it can be undone).
    pub set_up: bool,
}

pub fn info(paths: &Paths, extra: &[ExtraFolder]) -> Info {
    let a = available();
    let ok = a.is_ok();
    Info {
        available: ok,
        note: a.err(),
        folders: load_grants(paths).len(),
        needs_setup: ok && needs_windows_ok(paths, extra),
        set_up: ok && has_windows_ok(paths),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grant {
    path: String,
    write: bool,
    /// For that one folder only (a folder above Peak's), not what's inside.
    #[serde(default)]
    here: bool,
}

fn load_grants(paths: &Paths) -> Vec<Grant> {
    std::fs::read(grants_file(paths)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg_attr(not(windows), allow(dead_code))]
fn save_grants(paths: &Paths, grants: &[Grant]) -> Result<()> {
    std::fs::create_dir_all(data_dir(paths))?;
    std::fs::write(grants_file(paths), serde_json::to_vec_pretty(grants)?)?;
    Ok(())
}

/// The folders a protected game needs, plus the player's extra folders.
pub fn access_for(paths: &Paths, id: &str, game_dir: &Path, java: &Path, extra: &[ExtraFolder], network: bool) -> Access {
    // Shared keybinds, settings and packs are linked in from Peak's shared
    // folder: readable, but a protected game can't add to it or change the
    // defaults other instances get.
    let mut read = vec![paths.libraries(), paths.versions(), paths.assets(), paths.runtimes(), super::shared::dir(paths)];
    // Java's own folder (bin\javaw.exe -> the folder above bin).
    if let Some(home) = java.parent().and_then(Path::parent) {
        read.push(home.to_path_buf());
    }
    let mut write = vec![game_dir.to_path_buf(), home_dir(paths, id), temp_dir(paths, id), paths.assets().join("skins")];
    for f in extra {
        let p = PathBuf::from(f.path.trim());
        if f.path.trim().is_empty() || !p.is_absolute() {
            continue;
        }
        if f.write {
            write.push(p);
        } else {
            read.push(p);
        }
    }
    read.retain(|p| p.exists());
    Access { read, write, network }
}

/// Environment variables that point mods at the protected home instead of
/// the real user folders, and drop anything that looks like a secret.
pub fn environment(paths: &Paths, id: &str, base: impl Iterator<Item = (String, String)>, extra: &[(String, String)]) -> Vec<(String, String)> {
    let home = home_dir(paths, id);
    let temp = temp_dir(paths, id);
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    let secretish = |k: &str| {
        let k = k.to_ascii_uppercase();
        ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "APIKEY", "API_KEY", "CREDENTIAL"].iter().any(|w| k.contains(w))
    };
    let overrides = [
        ("TEMP", s(temp.clone())),
        ("TMP", s(temp.clone())),
        ("TMPDIR", s(temp)),
        ("USERPROFILE", s(home.clone())),
        ("HOME", s(home.clone())),
        ("APPDATA", s(home.join("AppData").join("Roaming"))),
        ("LOCALAPPDATA", s(home.join("AppData").join("Local"))),
    ];
    let mut env: Vec<(String, String)> = base
        .filter(|(k, _)| !secretish(k) && !overrides.iter().any(|(o, _)| o.eq_ignore_ascii_case(k)))
        .collect();
    env.extend(overrides.into_iter().map(|(k, v)| (k.to_string(), v)));
    for (k, v) in extra {
        env.retain(|(x, _)| !x.eq_ignore_ascii_case(k));
        env.push((k.clone(), v.clone()));
    }
    env
}

/// Java settings that unpack native libraries (DLLs) into the folder of their own.
const NATIVE_EXTRACT: &[&str] = &["-Djna.tmpdir=", "-Dorg.lwjgl.system.SharedLibraryExtractPath=", "-Dio.netty.native.workdir="];

/// The game's Java arguments for protected play: home and temp files go to
/// the protected folders (Java on Windows ignores the environment for
/// these), and native libraries are unpacked into protected play's own
/// folder instead of the version's shared one, which a protected game may
/// only read (otherwise a mod could leave a DLL there for a normal launch).
/// `opener` is the folder from [`java8_opener`].
pub fn java_args(paths: &Paths, id: &str, opener: Option<&Path>, plan_args: &[String]) -> Vec<String> {
    let natives = temp_dir(paths, id).join("natives");
    let mut args = vec![
        format!("-Duser.home={}", home_dir(paths, id).to_string_lossy()),
        format!("-Djava.io.tmpdir={}", temp_dir(paths, id).to_string_lossy()),
    ];
    args.extend(opener.map(|dir| format!("-Xbootclasspath/p:{}", dir.to_string_lossy())));
    args.extend(plan_args.iter().map(|a| match NATIVE_EXTRACT.iter().find(|p| a.starts_with(**p)) {
        Some(p) => format!("{p}{}", natives.to_string_lossy()),
        None => a.clone(),
    }));
    args
}

fn make_dirs(paths: &Paths, access: &Access) -> Result<()> {
    for d in [super::shared::dir(paths), paths.assets().join("skins")] {
        std::fs::create_dir_all(d)?;
    }
    // The instance's own home and temp folders, with what mods expect in them.
    let (homes, temps) = (data_dir(paths).join("home"), data_dir(paths).join("temp"));
    for w in &access.write {
        if w.parent() == Some(homes.as_path()) {
            std::fs::create_dir_all(w.join("AppData").join("Roaming"))?;
            std::fs::create_dir_all(w.join("AppData").join("Local"))?;
        } else if w.parent() == Some(temps.as_path()) {
            std::fs::create_dir_all(w.join("natives"))?;
        }
    }
    Ok(())
}

/// What happened in a protected game's last session, shown on its page.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub ended: chrono::DateTime<chrono::Utc>,
    pub minutes: u64,
    pub offline: bool,
    /// Folders it tried to use and was kept out of.
    pub refused: Vec<String>,
}

pub async fn save_report(paths: &Paths, id: &str, report: &Report) -> Result<()> {
    tokio::fs::create_dir_all(reports_dir(paths)).await?;
    tokio::fs::write(reports_dir(paths).join(format!("{id}.json")), serde_json::to_vec_pretty(report)?).await?;
    Ok(())
}

pub async fn load_report(paths: &Paths, id: &str) -> Option<Report> {
    let bytes = tokio::fs::read(reports_dir(paths).join(format!("{id}.json"))).await.ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Notices mods that aren't on Modrinth or CurseForge showing up in an
/// instance (dropped into its folder, say) since Peak last looked. With
/// `auto` on, an instance that follows Settings while Settings protects
/// nothing is switched to protected. Returns the new mod's name when that
/// happens. The caller saves the instance.
pub async fn check_new_mods(paths: &Paths, inst: &mut super::instances::Instance, settings: &super::settings::Settings) -> Option<String> {
    let mods = super::modrinth::list(paths, &inst.id, super::modrinth::Kind::Mod).await.ok()?;
    let unknown: Vec<String> = mods.iter().filter(|m| m.enabled && m.project_id.is_none()).map(|m| m.file_name.clone()).collect();
    let before = inst.protection_seen.replace(unknown.clone());
    // First look: remember what's there without acting on it.
    let before = before?;
    let new = unknown.into_iter().find(|m| !before.contains(m))?;
    let follows_off = inst.protection.is_none() && settings.protection == "off";
    (settings.protection_new_mods && follows_off).then(|| {
        inst.protection = Some("on".into());
        new
    })
}

/// Watches a protected game's log for folders it was refused, so Peak can
/// offer to let that instance use them. Places a mod has no business in
/// (app data, where browsers and launchers keep logins, or the whole user
/// folder) are never offered.
pub struct RefusedFolders {
    /// Already usable: Peak's folder, the instance and allowed folders.
    ignore: Vec<PathBuf>,
    /// Never offered, nor anything inside.
    never: Vec<PathBuf>,
    /// Never offered, nor anything that holds them (C:\Users, C:\).
    holders: Vec<PathBuf>,
    /// Hidden from the game (Linux and macOS): a "no such file" there
    /// means it was kept out.
    hidden: Vec<PathBuf>,
    seen: std::collections::HashSet<PathBuf>,
    found: Vec<PathBuf>,
}

impl RefusedFolders {
    pub fn new(paths: &Paths, game_dir: &Path, allowed: &[ExtraFolder]) -> Self {
        let mut ignore = vec![paths.root.clone(), game_dir.to_path_buf()];
        ignore.extend(allowed.iter().map(|f| PathBuf::from(&f.path)));
        let mut never = Vec::new();
        let mut holders = vec![paths.root.clone()];
        for var in ["APPDATA", "LOCALAPPDATA", "ProgramData", "SystemRoot", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(v) = std::env::var_os(var) {
                never.push(PathBuf::from(v));
            }
        }
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
        if let Some(home) = &home {
            // Where browsers, keyrings and other apps keep logins and settings.
            for p in ["AppData", "Library", ".ssh", ".gnupg", ".config", ".mozilla", ".var", ".pki", ".local/share/keyrings"] {
                never.push(home.join(p));
            }
            holders.push(home.clone());
        }
        let hidden = if cfg!(unix) { private_places(home.as_deref(), cfg!(target_os = "macos")) } else { Vec::new() };
        Self { ignore, never, holders, hidden, seen: Default::default(), found: Vec::new() }
    }

    /// The folder to offer for this log line, the first time it shows up.
    pub fn check(&mut self, line: &str) -> Option<PathBuf> {
        let (path, missing) = refused_path(line)?;
        // "No such file" only counts where the sandbox hides things.
        if missing && !self.hidden.iter().any(|h| same_or_inside(&path, h)) {
            return None;
        }
        // A file: offer the folder it's in.
        let folder = if path.extension().is_some() { path.parent()?.to_path_buf() } else { path };
        if folder.parent().is_none() || folder.components().count() < 3 {
            return None; // a drive root or something like C:\Users
        }
        let under = |base: &PathBuf| same_or_inside(&folder, base);
        if self.never.iter().any(under) || self.ignore.iter().any(under) || self.holders.iter().any(|h| same_or_inside(h, &folder)) {
            return None;
        }
        if !self.seen.insert(folder.clone()) {
            return None;
        }
        self.found.push(folder.clone());
        Some(folder)
    }

    /// Every folder offered so far, oldest first.
    pub fn found(&self) -> Vec<String> {
        self.found.iter().map(|p| p.to_string_lossy().into_owned()).collect()
    }
}

fn same_or_inside(path: &Path, base: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (p, b) = (low(path), low(base));
    !b.is_empty() && (p == b || p.starts_with(&format!("{b}\\")))
}

/// The path in a Java error about a file the game couldn't use, if the
/// line is one, and whether the error was "no such file" (how a hidden
/// folder looks on Linux and macOS) rather than a refusal.
fn refused_path(line: &str) -> Option<(PathBuf, bool)> {
    const REFUSED: [&str; 3] = ["Access is denied", "Read-only file system", "Operation not permitted"];
    let after = |key: &str| line.find(key).map(|i| &line[i + key.len()..]);
    let (rest, missing) = if let Some(rest) = after("AccessDeniedException: ") {
        (rest, false)
    } else if let Some(rest) = after("NoSuchFileException: ") {
        (rest, true)
    } else if let Some(rest) = after("FileSystemException: ") {
        // "path: Read-only file system"
        let (path, why) = rest.rsplit_once(": ")?;
        REFUSED.contains(&why.trim()).then_some((path, false))?
    } else if let Some(rest) = after("FileNotFoundException: ") {
        // "path (Access is denied)"
        let (path, why) = rest.trim_end().strip_suffix(')')?.rsplit_once(" (")?;
        if REFUSED.contains(&why) {
            (path, false)
        } else if why == "No such file or directory" {
            (path, true)
        } else {
            return None;
        }
    } else {
        return None;
    };
    // "C:\a\b -> C:\c" (moves) or trailing details: keep the first path.
    let path = rest.split(" -> ").next()?.trim();
    let p = PathBuf::from(path);
    p.is_absolute().then_some((p, missing))
}

/// Whether this launch should be protected; the reason, for the game log.
pub async fn decide(paths: &Paths, inst: &super::instances::Instance, settings: &super::settings::Settings) -> Option<String> {
    let own = inst.protection.as_deref().filter(|m| matches!(*m, "on" | "off"));
    match own.unwrap_or(settings.protection.as_str()) {
        "on" if own.is_some() => Some("switched on for this instance".into()),
        "on" => Some("switched on for every instance".into()),
        "unknown" => match super::modrinth::list(paths, &inst.id, super::modrinth::Kind::Mod).await {
            Ok(mods) => {
                let unknown: Vec<_> = mods.iter().filter(|m| m.enabled && m.project_id.is_none()).collect();
                match unknown.len() {
                    0 => None,
                    1 => Some(format!("{} isn't on Modrinth or CurseForge", unknown[0].file_name)),
                    n => Some(format!("{n} mods aren't on Modrinth or CurseForge")),
                }
            }
            // Can't tell what's installed: better safe.
            Err(_) => Some("Peak couldn't check this instance's mods".into()),
        },
        _ => None,
    }
}

/// Take back the mouse-cursor right a protected game had if Peak closed
/// while it ran. `ours` is false when another copy of Peak is running, whose
/// game may still need it. Call before any window opens.
pub fn clear_cursor_grants(ours: bool) {
    #[cfg(windows)]
    win::cursor::clear_leftovers(ours);
    #[cfg(not(windows))]
    let _ = ours;
}

#[cfg(windows)]
pub use win::{admin_helper, allow_once, has_windows_ok, needs_windows_ok, revoke_all, spawn, undo_once, Process};

#[cfg(not(windows))]
pub use other::{admin_helper, allow_once, has_windows_ok, needs_windows_ok, revoke_all, undo_once};

#[cfg(unix)]
pub use unix::{spawn, Process};

#[cfg(not(any(windows, unix)))]
pub use other::{spawn, Process};

/// A started protected game.
pub struct Spawned {
    pub pid: u32,
    pub stdout: Box<dyn tokio::io::AsyncRead + Send + Unpin>,
    pub stderr: Box<dyn tokio::io::AsyncRead + Send + Unpin>,
    pub process: Process,
    /// Web links the game asked to open. Programs it starts are as shut in as
    /// it is, so Peak has to open them (Windows only for now).
    pub links: tokio::sync::mpsc::Receiver<String>,
}

// ---------------------------------------------------------------- web links

/// Stands in for Java 8's own link opener; see java8/ for its source.
const JAVA8_OPENER: &[u8] = include_bytes!("../../java8/sun/awt/windows/WDesktopPeer.class");

/// Minecraft 1.12 and older ask Windows to open a link from inside the game's
/// own process, where nobody can see it. For Java 8, puts a replacement in
/// place that starts rundll32 like newer versions do, and returns the folder
/// to put in front of Java's own classes.
pub fn java8_opener(paths: &Paths, java: &Path) -> Option<PathBuf> {
    let home = java.parent()?.parent()?;
    // Only Java 8 and older have rt.jar (in a JDK it's under jre).
    if !cfg!(windows) || !(home.join("lib").join("rt.jar").exists() || home.join("jre").join("lib").join("rt.jar").exists()) {
        return None;
    }
    let dir = data_dir(paths).join("java8");
    let file = dir.join("sun").join("awt").join("windows").join("WDesktopPeer.class");
    if std::fs::read(&file).ok().as_deref() != Some(JAVA8_OPENER) {
        std::fs::create_dir_all(file.parent()?).ok()?;
        std::fs::write(&file, JAVA8_OPENER).ok()?;
    }
    Some(dir)
}

/// The link in `rundll32 url.dll,FileProtocolHandler <link>`, which is how
/// Minecraft opens one on Windows.
#[cfg_attr(not(windows), allow(dead_code))]
fn link_in_command(line: &str) -> Option<String> {
    const CALL: &str = "url.dll,fileprotocolhandler";
    let lower = line.to_ascii_lowercase();
    let at = lower.find(CALL)?;
    if !lower[..at].contains("rundll32") {
        return None;
    }
    let link = line[at + CALL.len()..].trim().trim_matches('"').trim();
    (!link.is_empty()).then(|| link.to_string())
}

/// Whether a link from a protected game may be opened, cleaned up. Any mod can
/// ask, so only ordinary web pages count: no files, no other apps' links, and
/// nothing on this computer or the home network.
pub fn safe_link(link: &str) -> Option<String> {
    if link.len() > 2048 {
        return None;
    }
    let url = reqwest::Url::parse(link).ok()?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    // Plain numbers and one-word names are routers, NAS boxes and the like.
    let numeric = host.starts_with('[') || host.parse::<std::net::Ipv4Addr>().is_ok();
    let local = [".local", ".localhost", ".lan", ".home", ".internal", ".home.arpa"].iter().any(|e| host.ends_with(e));
    (!numeric && !local && host.contains('.')).then(|| url.to_string())
}

/// Keeps a mod from burying the player in browser tabs.
#[derive(Default)]
pub struct LinkLimit(std::collections::VecDeque<std::time::Instant>);

impl LinkLimit {
    /// Whether another link may be opened now: five a minute.
    pub fn allow(&mut self, now: std::time::Instant) -> bool {
        while self.0.front().is_some_and(|t| now.duration_since(*t).as_secs() >= 60) {
            self.0.pop_front();
        }
        let ok = self.0.len() < 5;
        if ok {
            self.0.push_back(now);
        }
        ok
    }
}

/// Quote one argument the way Windows programs (and Java) split command lines.
pub fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\u{b}', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                out.push('"');
                slashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

/// Linux and macOS: nothing to set up or take back, since the sandbox is
/// made fresh for each game and changes no folders.
#[cfg(not(windows))]
mod other {
    use super::*;

    #[cfg(not(unix))]
    pub struct Process;

    #[cfg(not(unix))]
    impl Process {
        pub async fn wait(&self) -> Option<i32> {
            None
        }
        pub fn kill(&self) {}
    }

    #[cfg(not(unix))]
    pub async fn spawn(_paths: &Paths, _program: &Path, _args: &[String], _env: &[(String, String)], _cwd: &Path, _access: &Access) -> Result<Spawned> {
        Err(Error::msg(available().unwrap_err()))
    }

    pub async fn revoke_all(_paths: &Paths) -> Result<()> {
        Ok(())
    }

    pub fn needs_windows_ok(_paths: &Paths, _extra: &[ExtraFolder]) -> bool {
        false
    }

    pub fn has_windows_ok(_paths: &Paths) -> bool {
        false
    }

    pub async fn allow_once(_paths: &Paths, _extra: &[ExtraFolder]) -> Result<()> {
        Ok(())
    }

    pub async fn undo_once(_paths: &Paths) -> Result<()> {
        Ok(())
    }

    pub fn admin_helper() -> Option<i32> {
        None
    }
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::process::Stdio;
    use tokio::process::{Child, Command};

    /// A protected game on Linux or macOS: bubblewrap or sandbox-exec, with
    /// the game inside it.
    pub struct Process {
        child: tokio::sync::Mutex<Child>,
    }

    impl Process {
        pub async fn wait(&self) -> Option<i32> {
            self.child.lock().await.wait().await.ok().and_then(|s| s.code())
        }

        pub fn kill(&self) {
            // bubblewrap takes the game down with it (--die-with-parent);
            // sandbox-exec has already become the game.
            if let Ok(mut c) = self.child.try_lock() {
                let _ = c.start_kill();
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn bwrap() -> Option<PathBuf> {
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        dirs.extend(["/usr/bin", "/bin", "/usr/local/bin"].map(PathBuf::from));
        dirs.into_iter().map(|d| d.join("bwrap")).find(|p| p.is_file())
    }

    #[cfg(target_os = "macos")]
    const SANDBOX_EXEC: &str = "/usr/bin/sandbox-exec";

    /// Whether a sandbox can be made here, or why not.
    pub fn check() -> std::result::Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            let Some(bwrap) = bwrap() else {
                return Err("Protected play on Linux uses bubblewrap, which isn't installed. Install the \"bubblewrap\" package (on Ubuntu and Debian: sudo apt install bubblewrap), then try again.".into());
            };
            let works = std::process::Command::new(bwrap)
                .args(["--ro-bind", "/", "/", "--dev", "/dev", "--unshare-pid", "--", "true"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            if works {
                Ok(())
            } else {
                Err("bubblewrap is installed but couldn't make a sandbox here. This system may have user namespaces switched off.".into())
            }
        }
        #[cfg(target_os = "macos")]
        {
            if Path::new(SANDBOX_EXEC).is_file() {
                Ok(())
            } else {
                Err("This Mac is missing sandbox-exec, which protected play needs.".into())
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            Err("Protected play isn't available on this system.".into())
        }
    }

    #[cfg(target_os = "linux")]
    fn sandboxed(program: &Path, args: &[String], cwd: &Path, access: &Access) -> Result<Command> {
        let bwrap = bwrap().ok_or_else(|| Error::msg(check().err().unwrap_or_default()))?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let hidden = private_places(home.as_deref(), false);
        // What a game window and its sound need.
        let mut desktop = vec![PathBuf::from("/tmp/.X11-unix")];
        if let Some(x) = std::env::var_os("XAUTHORITY") {
            desktop.push(x.into());
        }
        if let Some(rt) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
            let wayland = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
            for s in [wayland.as_str(), "pulse/native", "pipewire-0"] {
                desktop.push(rt.join(s));
            }
        }
        let mut cmd = Command::new(bwrap);
        cmd.args(bwrap_args(access, &hidden, |p| p.exists(), &desktop, cwd, program, args));
        Ok(cmd)
    }

    #[cfg(target_os = "macos")]
    fn sandboxed(program: &Path, args: &[String], _cwd: &Path, access: &Access) -> Result<Command> {
        // The sandbox compares real paths (/private/var, not /var).
        let real = |p: &PathBuf| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        let access = Access { read: access.read.iter().map(real).collect(), write: access.write.iter().map(real).collect(), network: access.network };
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let profile = macos_profile(&access, &private_places(home.as_deref(), true));
        let mut cmd = Command::new(SANDBOX_EXEC);
        cmd.arg("-p").arg(profile).arg(program).args(args);
        Ok(cmd)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn sandboxed(_program: &Path, _args: &[String], _cwd: &Path, _access: &Access) -> Result<Command> {
        Err(Error::msg(check().unwrap_err()))
    }

    pub async fn spawn(paths: &Paths, program: &Path, args: &[String], env: &[(String, String)], cwd: &Path, access: &Access) -> Result<Spawned> {
        check().map_err(Error::msg)?;
        make_dirs(paths, access)?;
        let mut cmd = sandboxed(program, args, cwd, access)?;
        cmd.env_clear()
            .envs(env.iter().cloned())
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| Error::msg(format!("Couldn't start the protected game: {e}")))?;
        let pid = child.id().unwrap_or(0);
        let stdout = child.stdout.take().ok_or_else(|| Error::msg("The game's output went missing"))?;
        let stderr = child.stderr.take().ok_or_else(|| Error::msg("The game's output went missing"))?;
        Ok(Spawned {
            pid,
            stdout: Box::new(stdout),
            stderr: Box::new(stderr),
            process: Process { child: tokio::sync::Mutex::new(child) },
            links: tokio::sync::mpsc::channel(1).1,
        })
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, LocalFree, SetHandleInformation, ERROR_SUCCESS, HANDLE, HANDLE_FLAG_INHERIT};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSidToSidW, GetNamedSecurityInfoW, SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W, GRANT_ACCESS, NO_MULTIPLE_TRUSTEE, REVOKE_ACCESS,
        SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
    };
    use windows_sys::Win32::Security::Isolation::{CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName};
    use windows_sys::Win32::Security::{
        AclSizeInformation, AddMandatoryAce, EqualSid, FreeSid, GetAce, GetAclInformation, GetSecurityDescriptorControl, InitializeAcl, InitializeSecurityDescriptor, SetFileSecurityW,
        SetSecurityDescriptorControl, SetSecurityDescriptorDacl, ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_REVISION, ACL_SIZE_INFORMATION, CONTAINER_INHERIT_ACE, DACL_SECURITY_INFORMATION,
        LABEL_SECURITY_INFORMATION, NO_INHERITANCE, OBJECT_INHERIT_ACE, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SECURITY_CAPABILITIES, SE_DACL_AUTO_INHERITED, SE_DACL_PROTECTED,
        SID_AND_ATTRIBUTES, SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    };
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess, InitializeProcThreadAttributeList, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject, CREATE_NO_WINDOW,
        CREATE_UNICODE_ENVIRONMENT, EXTENDED_STARTUPINFO_PRESENT, INFINITE, PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
        CREATE_SUSPENDED, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    };

    /// The container's name; its identity (SID) is derived from it.
    const CONTAINER: &str = "PeakLauncher.ProtectedPlay";
    const DISPLAY: &str = "Peak Launcher protected play";
    const DESCRIPTION: &str = "Runs Minecraft from Peak Launcher with access to only the folders it needs.";
    /// Network capabilities: internet, internet servers (LAN worlds), home network.
    const CAPABILITIES: &[&str] = &["S-1-15-3-1", "S-1-15-3-2", "S-1-15-3-3"];
    const SE_GROUP_ENABLED: u32 = 0x4;
    const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
    // File rights: read + run, or everything.
    const READ_RIGHTS: u32 = 0x0012_00A9;
    const ALL_RIGHTS: u32 = 0x001F_01FF;
    // Look into a folder (see the names in it) and pass through it.
    const LIST_RIGHTS: u32 = 0x0010_00A1;
    // A low integrity mark blocks nothing but writing.
    const SYSTEM_MANDATORY_LABEL_NO_WRITE_UP: u32 = 0x1;
    const ERROR_ALREADY_EXISTS_HR: i32 = 0x8007_00B7u32 as i32;

    fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
    }

    fn last_error(what: &str) -> Error {
        Error::msg(format!("{what}: {}", std::io::Error::last_os_error()))
    }

    /// A SID from the container APIs (freed with FreeSid).
    pub(super) struct ContainerSid(pub(super) PSID);
    impl Drop for ContainerSid {
        fn drop(&mut self) {
            unsafe { FreeSid(self.0) };
        }
    }

    /// A SID from ConvertStringSidToSid (freed with LocalFree).
    pub(super) struct LocalSid(pub(super) PSID);
    impl Drop for LocalSid {
        fn drop(&mut self) {
            unsafe { LocalFree(self.0 as _) };
        }
    }

    pub(super) fn container_sid() -> Result<ContainerSid> {
        let name = wide(CONTAINER);
        let mut sid: PSID = std::ptr::null_mut();
        let hr = unsafe { CreateAppContainerProfile(name.as_ptr(), wide(DISPLAY).as_ptr(), wide(DESCRIPTION).as_ptr(), std::ptr::null(), 0, &mut sid) };
        if hr == ERROR_ALREADY_EXISTS_HR {
            let hr = unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid) };
            if hr != 0 {
                return Err(Error::msg(format!("Couldn't open Peak's protected play container (error {hr:#x}).")));
            }
        } else if hr != 0 {
            return Err(Error::msg(format!("Couldn't set up Peak's protected play container (error {hr:#x}).")));
        }
        Ok(ContainerSid(sid))
    }

    pub(super) fn string_sid(s: &str) -> Result<LocalSid> {
        let mut sid: PSID = std::ptr::null_mut();
        if unsafe { ConvertStringSidToSidW(wide(s).as_ptr(), &mut sid) } == 0 {
            return Err(last_error("capability"));
        }
        Ok(LocalSid(sid))
    }

    /// The rights the container already has on `path` (from its own allow entries).
    fn current_rights(path: &Path, sid: PSID) -> Option<u32> {
        unsafe {
            let mut dacl: *mut ACL = std::ptr::null_mut();
            let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
            let err = GetNamedSecurityInfoW(wide(path).as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut sd);
            if err != ERROR_SUCCESS {
                return None;
            }
            let rights = rights_in(dacl, sid);
            LocalFree(sd as _);
            Some(rights)
        }
    }

    /// What `sid`'s own allow entries in `dacl` add up to.
    fn rights_in(dacl: *mut ACL, sid: PSID) -> u32 {
        let mut rights = 0u32;
        if dacl.is_null() {
            return rights;
        }
        unsafe {
            let mut info: ACL_SIZE_INFORMATION = std::mem::zeroed();
            if GetAclInformation(dacl, &mut info as *mut _ as *mut _, std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32, AclSizeInformation) != 0 {
                for i in 0..info.AceCount {
                    let mut ace: *mut core::ffi::c_void = std::ptr::null_mut();
                    if GetAce(dacl, i, &mut ace) == 0 {
                        continue;
                    }
                    let header = &*(ace as *const ACE_HEADER);
                    if header.AceType != ACCESS_ALLOWED_ACE_TYPE {
                        continue;
                    }
                    let allowed = &*(ace as *const ACCESS_ALLOWED_ACE);
                    let ace_sid = &allowed.SidStart as *const u32 as PSID;
                    if EqualSid(ace_sid, sid) != 0 {
                        rights |= allowed.Mask;
                    }
                }
            }
        }
        rights
    }

    /// Give (or take back) the container's access to a file or folder.
    /// `tree`: for everything inside a folder too (Windows passes it down).
    /// Otherwise it's for that one folder only, and what's inside isn't touched.
    fn set_access(path: &Path, sid: PSID, rights: u32, revoke: bool, tree: bool) -> Result<()> {
        unsafe {
            let p = wide(path);
            let mut dacl: *mut ACL = std::ptr::null_mut();
            let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
            let err = GetNamedSecurityInfoW(p.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut sd);
            if err != ERROR_SUCCESS {
                return Err(Error::msg(format!("Couldn't read the permissions of {} (error {err}).", path.display())));
            }
            let entry = EXPLICIT_ACCESS_W {
                grfAccessPermissions: rights,
                grfAccessMode: if revoke { REVOKE_ACCESS } else { GRANT_ACCESS },
                grfInheritance: if tree && path.is_dir() { SUB_CONTAINERS_AND_OBJECTS_INHERIT } else { NO_INHERITANCE },
                Trustee: TRUSTEE_W {
                    pMultipleTrustee: std::ptr::null_mut(),
                    MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                    TrusteeForm: TRUSTEE_IS_SID,
                    TrusteeType: TRUSTEE_IS_UNKNOWN,
                    ptstrName: sid as *mut u16,
                },
            };
            let mut new_acl: *mut ACL = std::ptr::null_mut();
            let err = SetEntriesInAclW(1, &entry, dacl, &mut new_acl);
            if err != ERROR_SUCCESS {
                LocalFree(sd as _);
                return Err(Error::msg(format!("Couldn't change the permissions of {} (error {err}).", path.display())));
            }
            let err = if tree {
                // Windows passes the change down to everything inside.
                SetNamedSecurityInfoW(p.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), new_acl, std::ptr::null())
            } else {
                // Straight onto the folder itself: SetNamedSecurityInfo would
                // walk everything inside it (a whole user folder, say).
                let mut control = 0u16;
                let mut revision = 0u32;
                GetSecurityDescriptorControl(sd, &mut control, &mut revision);
                let mut buf = [0u64; 8];
                let one = buf.as_mut_ptr() as PSECURITY_DESCRIPTOR;
                let keep = SE_DACL_AUTO_INHERITED | SE_DACL_PROTECTED;
                if InitializeSecurityDescriptor(one, 1) == 0
                    || SetSecurityDescriptorDacl(one, 1, new_acl, 0) == 0
                    || SetSecurityDescriptorControl(one, keep, control & keep) == 0
                    || SetFileSecurityW(p.as_ptr(), DACL_SECURITY_INFORMATION, one) == 0
                {
                    GetLastError()
                } else {
                    ERROR_SUCCESS
                }
            };
            LocalFree(new_acl as _);
            LocalFree(sd as _);
            if err != ERROR_SUCCESS {
                return Err(Error::msg(format!(
                    "Couldn't let protected play use {} (error {err}). Peak's folders need to be on an NTFS drive.",
                    path.display()
                )));
            }
            Ok(())
        }
    }

    /// Mark a folder and everything in it as low integrity, or take the mark
    /// off. Protected games run at low integrity, and Windows stops those
    /// changing anything that isn't marked, whatever its permissions say.
    fn set_low_label(path: &Path, on: bool) -> Result<()> {
        let low = string_sid("S-1-16-4096")?;
        unsafe {
            let mut buf = [0u32; 32];
            let acl = buf.as_mut_ptr() as *mut ACL;
            let ok = InitializeAcl(acl, std::mem::size_of_val(&buf) as u32, ACL_REVISION) != 0
                && (!on || AddMandatoryAce(acl, ACL_REVISION, OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE, SYSTEM_MANDATORY_LABEL_NO_WRITE_UP, low.0) != 0);
            if !ok {
                return Err(last_error("integrity label"));
            }
            let err = SetNamedSecurityInfoW(wide(path).as_ptr(), SE_FILE_OBJECT, LABEL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null(), acl);
            if err != ERROR_SUCCESS {
                return Err(Error::msg(format!("Couldn't let protected play change files in {} (error {err}).", path.display())));
            }
        }
        Ok(())
    }

    fn has_rights(path: &Path, sid: PSID, need: u32) -> bool {
        current_rights(path, sid).map(|r| r & need == need).unwrap_or(false)
    }

    /// Make sure the container can use everything in `access`; record new grants.
    fn grant_all(paths: &Paths, sid: PSID, access: &Access) -> Result<()> {
        let mut grants = load_grants(paths);
        // A folder that used to be writable and now is only read (Peak's
        // shared folder): take the old access back first.
        for path in access.read.iter().filter(|p| !access.write.contains(p)) {
            let key = path.to_string_lossy().into_owned();
            if grants.iter().any(|g| g.path == key && g.write && !g.here) {
                set_access(path, sid, 0, true, true)?;
                if path.is_dir() {
                    set_low_label(path, false)?;
                }
                grants.retain(|g| g.path != key);
                save_grants(paths, &grants)?;
            }
        }
        let wanted = access.read.iter().map(|p| (p, false)).chain(access.write.iter().map(|p| (p, true)));
        for (path, write) in wanted {
            let need = if write { ALL_RIGHTS } else { READ_RIGHTS };
            if has_rights(path, sid, need) {
                continue;
            }
            let key = path.to_string_lossy().into_owned();
            // Recorded first, so it can always be taken back later.
            if !grants.iter().any(|g| g.path == key && (g.write || !write)) {
                grants.retain(|g| g.path != key);
                grants.push(Grant { path: key, write, here: false });
                save_grants(paths, &grants)?;
            }
            if let Err(e) = set_access(path, sid, need, false, true) {
                // Folders the game only reads may already be readable by
                // every app (Java in Program Files, say): that's fine.
                if write || !all_apps_have(path, READ_RIGHTS) {
                    return Err(e);
                }
                continue;
            }
            if write && path.is_dir() {
                set_low_label(path, true)?;
            }
        }

        // Java looks up each folder on the way to a file to find its real
        // name, so the game may list the folders above its own: it sees the
        // names in them but can't open anything there.
        let mut above = std::collections::BTreeSet::new();
        for p in access.read.iter().chain(&access.write) {
            let mut cur = p.parent();
            while let Some(a) = cur.filter(|a| a.parent().is_some()) {
                above.insert(a.to_path_buf());
                cur = a.parent();
            }
        }
        for dir in above {
            if has_rights(&dir, sid, LIST_RIGHTS) || all_apps_have(&dir, LIST_RIGHTS) {
                continue;
            }
            let key = dir.to_string_lossy().into_owned();
            grants.push(Grant { path: key.clone(), write: false, here: true });
            save_grants(paths, &grants)?;
            // Windows' own folders (like C:\Users) refuse; that's fine.
            if set_access(&dir, sid, LIST_RIGHTS, false, false).is_err() {
                grants.retain(|g| g.path != key);
                save_grants(paths, &grants)?;
            }
        }
        Ok(())
    }

    /// Whether every app container has these rights already (Program Files, Windows).
    fn all_apps_have(path: &Path, need: u32) -> bool {
        let Ok(all) = string_sid("S-1-15-2-1") else { return false };
        has_rights(path, all.0, need)
    }

    /// Take back every folder access Peak gave protected play.
    pub async fn revoke_all(paths: &Paths) -> Result<()> {
        let paths = paths.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let grants = load_grants(&paths);
            if grants.is_empty() {
                return Ok(());
            }
            let sid = container_sid()?;
            let mut left = Vec::new();
            for g in grants {
                let p = PathBuf::from(&g.path);
                if !p.exists() {
                    continue;
                }
                let undone = set_access(&p, sid.0, ALL_RIGHTS, true, !g.here).is_ok() && (!g.write || !p.is_dir() || set_low_label(&p, false).is_ok());
                if !undone {
                    left.push(g);
                }
            }
            save_grants(&paths, &left)
        })
        .await
        .map_err(|e| Error::msg(e.to_string()))?
    }

    const ALLOW_ARG: &str = "--protected-play-allow";
    const REMOVE_ARG: &str = "--protected-play-remove";

    /// Folders above `dirs` that only Windows (an administrator) can open up,
    /// like C:\ and C:\Users. Folders in the player's own user folder Peak
    /// handles by itself at launch.
    fn windows_owned_above<'a>(dirs: impl IntoIterator<Item = &'a Path>) -> std::collections::BTreeSet<PathBuf> {
        let profile = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let mut out = std::collections::BTreeSet::new();
        for d in dirs {
            for a in d.ancestors().skip(1) {
                if profile.as_ref().is_some_and(|p| a.starts_with(p)) {
                    continue;
                }
                out.insert(a.to_path_buf());
            }
        }
        out
    }

    /// The Windows-owned folders protected games still can't look into.
    fn missing_ok(sid: PSID, dirs: &[PathBuf]) -> Vec<PathBuf> {
        windows_owned_above(dirs.iter().map(PathBuf::as_path)).into_iter().filter(|a| !has_rights(a, sid, LIST_RIGHTS) && !all_apps_have(a, LIST_RIGHTS)).collect()
    }

    /// The Windows-owned folders Peak has opened up (for undoing it).
    fn given_ok(sid: PSID, dirs: &[PathBuf]) -> Vec<PathBuf> {
        windows_owned_above(dirs.iter().map(PathBuf::as_path)).into_iter().filter(|a| current_rights(a, sid).unwrap_or(0) != 0).collect()
    }

    /// Where protected games' files can be: Peak's folder and the player's extra folders.
    fn places(paths: &Paths, extra: &[ExtraFolder]) -> Vec<PathBuf> {
        let mut v = vec![paths.root.clone()];
        v.extend(extra.iter().map(|f| PathBuf::from(f.path.trim())).filter(|p| p.is_absolute()));
        v
    }

    /// Whether the one-time OK from Windows is still needed.
    pub fn needs_windows_ok(paths: &Paths, extra: &[ExtraFolder]) -> bool {
        container_sid().map(|sid| !missing_ok(sid.0, &places(paths, extra)).is_empty()).unwrap_or(false)
    }

    /// Whether Peak has the one-time OK from Windows (so there's something to undo).
    pub fn has_windows_ok(paths: &Paths) -> bool {
        container_sid().map(|sid| !given_ok(sid.0, &[paths.root.clone()]).is_empty()).unwrap_or(false)
    }

    /// Run Peak again as administrator (Windows asks the player) to give or
    /// take back the "see the names" permission on Windows-owned folders.
    fn run_as_admin(arg: &str, dirs: &[PathBuf]) -> Result<()> {
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
        let exe = std::env::current_exe()?;
        let mut params = arg.to_string();
        for d in dirs {
            params.push(' ');
            params.push_str(&quote_arg(&d.to_string_lossy()));
        }
        let (verb, file, params) = (wide("runas"), wide(&exe), wide(&params));
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = params.as_ptr();
            info.nShow = 0;
            if ShellExecuteExW(&mut info) == 0 {
                return Err(if GetLastError() == 1223 {
                    Error::msg("Windows didn't give permission, so nothing was changed.")
                } else {
                    last_error("Couldn't ask Windows for permission")
                });
            }
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 1u32;
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
            if code != 0 {
                return Err(Error::msg("Windows gave permission, but Peak couldn't finish setting up protected play."));
            }
        }
        Ok(())
    }

    /// Ask Windows once to let protected games see the names in folders like
    /// C:\ and C:\Users (Java needs to look up each folder on a path). They
    /// still can't open anything there.
    pub async fn allow_once(paths: &Paths, extra: &[ExtraFolder]) -> Result<()> {
        let places = places(paths, extra);
        tokio::task::spawn_blocking(move || {
            let sid = container_sid()?;
            let missing = missing_ok(sid.0, &places);
            if missing.is_empty() {
                return Ok(());
            }
            run_as_admin(ALLOW_ARG, &missing)
        })
        .await
        .map_err(|e| Error::msg(e.to_string()))?
    }

    /// Take the one-time permission back (Windows asks again).
    pub async fn undo_once(paths: &Paths) -> Result<()> {
        let root = paths.root.clone();
        tokio::task::spawn_blocking(move || {
            let sid = container_sid()?;
            let given = given_ok(sid.0, &[root]);
            if given.is_empty() {
                return Ok(());
            }
            run_as_admin(REMOVE_ARG, &given)
        })
        .await
        .map_err(|e| Error::msg(e.to_string()))?
    }

    /// When Peak was started as the administrator helper: do the job and
    /// say how it went (the exit code). None for a normal start.
    pub fn admin_helper() -> Option<i32> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let revoke = match args.first().map(String::as_str) {
            Some(ALLOW_ARG) => false,
            Some(REMOVE_ARG) => true,
            _ => return None,
        };
        let Ok(sid) = container_sid() else { return Some(1) };
        // Only folders, only "see the names", only for protected play.
        let ok = args[1..].iter().map(PathBuf::from).filter(|p| p.is_dir()).all(|p| set_access(&p, sid.0, LIST_RIGHTS, revoke, false).is_ok());
        Some(if ok { 0 } else { 1 })
    }

    #[test]
    fn only_folders_outside_the_user_folder_need_windows() {
        let profile = PathBuf::from(std::env::var_os("USERPROFILE").unwrap());
        let peak = profile.join("AppData").join("Roaming").join("PeakLauncher");
        let above = windows_owned_above([peak.as_path()]);
        let drive = profile.ancestors().last().unwrap().to_path_buf();
        assert!(above.contains(&drive));
        assert!(above.contains(profile.parent().unwrap()));
        assert!(!above.iter().any(|a| a.starts_with(&profile)));
        // The live state on this computer, for a look.
        println!("needs Windows' OK: {}", needs_windows_ok(&Paths { root: peak }, &[]));
    }

    struct Owned(HANDLE);
    unsafe impl Send for Owned {}
    unsafe impl Sync for Owned {}
    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Moving and holding the mouse cursor (SetCursorPos, ClipCursor) needs a
    /// right on the desktop session that containers don't get. Without it
    /// Minecraft 1.12 and older (LWJGL 2) can't keep the cursor in the middle
    /// of the window and the camera spins. Protected games get just that
    /// right while one is running; it goes when the last one closes.
    ///
    /// The right goes to a capability only protected games carry, not to the
    /// container itself: with an entry for a container on the desktop
    /// session, every Chromium-based program (Peak's own window included)
    /// fails to start its GPU process.
    pub(super) mod cursor {
        use super::*;
        use std::sync::Mutex;
        use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SetSecurityInfo, SE_WINDOW_OBJECT};
        use windows_sys::Win32::System::StationsAndDesktops::{CloseWindowStation, GetProcessWindowStation, GetUserObjectInformationW, OpenWindowStationW, UOI_NAME};

        /// DeriveCapabilitySidsFromName("peakProtectedPlayCursor"). Always the
        /// same, so a grant left behind can be found and taken back.
        pub const CAPABILITY: &str = "S-1-15-3-1024-3883835813-1875142540-3809084214-1854078334-2509553184-568253387-2173977531-1510381177";
        // WINSTA_READATTRIBUTES | WINSTA_WRITEATTRIBUTES
        const CURSOR_RIGHTS: u32 = 0x2 | 0x10;
        const READ_CONTROL: u32 = 0x0002_0000;
        const WRITE_DAC: u32 = 0x0004_0000;

        static GAMES: Mutex<usize> = Mutex::new(0);

        /// Held by each running protected game.
        pub struct Grant;

        impl Grant {
            pub fn take() -> Grant {
                let mut games = GAMES.lock().unwrap_or_else(|e| e.into_inner());
                if let Err(e) = string_sid(CAPABILITY).and_then(|cap| set(cap.0, false)) {
                    // The game still runs; only older versions' mouse look suffers.
                    eprintln!("protected play: couldn't allow the cursor: {e}");
                }
                *games += 1;
                Grant
            }
        }

        impl Drop for Grant {
            fn drop(&mut self) {
                let mut games = GAMES.lock().unwrap_or_else(|e| e.into_inner());
                *games = games.saturating_sub(1);
                if *games > 0 {
                    return;
                }
                if let Ok(cap) = string_sid(CAPABILITY) {
                    let _ = set(cap.0, true);
                }
            }
        }

        /// Take back a grant left behind when Peak was closed mid-game (or
        /// killed), including 0.1.38's grant to the container itself, which
        /// stops Peak's window from drawing. Run before any window opens.
        pub fn clear_leftovers(ours: bool) {
            if ours && let Ok(cap) = string_sid(CAPABILITY) {
                let _ = set(cap.0, true);
            }
            // Without creating the container if it doesn't exist yet.
            let mut sid: PSID = std::ptr::null_mut();
            if unsafe { DeriveAppContainerSidFromAppContainerName(wide(CONTAINER).as_ptr(), &mut sid) } == 0 {
                let sid = ContainerSid(sid);
                let _ = set(sid.0, true);
            }
        }

        /// Whether `sid` may move the cursor right now.
        #[cfg(test)]
        pub(in crate::launcher::protect) fn allowed(sid: PSID) -> bool {
            with_station(READ_CONTROL, |station| unsafe {
                let mut dacl: *mut ACL = std::ptr::null_mut();
                let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
                let err = GetSecurityInfo(station, SE_WINDOW_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut sd);
                if err != ERROR_SUCCESS {
                    return Err(Error::msg(format!("window station access: error {err}")));
                }
                let rights = rights_in(dacl, sid);
                LocalFree(sd as _);
                Ok(rights & CURSOR_RIGHTS == CURSOR_RIGHTS)
            })
            .unwrap_or(false)
        }

        /// Open our window station (normally WinSta0) with `access`.
        fn with_station<T>(access: u32, f: impl FnOnce(HANDLE) -> Result<T>) -> Result<T> {
            let mut name = [0u16; 256];
            let mut needed = 0u32;
            let own = unsafe { GetProcessWindowStation() };
            if own.is_null() || unsafe { GetUserObjectInformationW(own, UOI_NAME, name.as_mut_ptr() as _, std::mem::size_of_val(&name) as u32, &mut needed) } == 0 {
                return Err(last_error("window station"));
            }
            // The name comes back ending in a null.
            let station = unsafe { OpenWindowStationW(name.as_ptr(), 0, access) };
            if station.is_null() {
                return Err(last_error("window station"));
            }
            let result = f(station as HANDLE);
            unsafe { CloseWindowStation(station) };
            result
        }

        /// Leave the right behind the way 0.1.38 did when it was killed.
        #[cfg(test)]
        pub(in crate::launcher::protect) fn leave_old_grant() {
            let sid = container_sid().unwrap();
            set(sid.0, false).unwrap();
        }

        /// Give (or take back) `sid`'s cursor right.
        fn set(sid: PSID, revoke: bool) -> Result<()> {
            with_station(READ_CONTROL | WRITE_DAC, |station| unsafe {
                let mut dacl: *mut ACL = std::ptr::null_mut();
                let mut sd: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
                let err = GetSecurityInfo(station, SE_WINDOW_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), &mut dacl, std::ptr::null_mut(), &mut sd);
                if err != ERROR_SUCCESS {
                    return Err(Error::msg(format!("window station access: error {err}")));
                }
                let entry = EXPLICIT_ACCESS_W {
                    grfAccessPermissions: CURSOR_RIGHTS,
                    grfAccessMode: if revoke { REVOKE_ACCESS } else { GRANT_ACCESS },
                    grfInheritance: NO_INHERITANCE,
                    Trustee: TRUSTEE_W { pMultipleTrustee: std::ptr::null_mut(), MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE, TrusteeForm: TRUSTEE_IS_SID, TrusteeType: TRUSTEE_IS_UNKNOWN, ptstrName: sid as _ },
                };
                let mut new_dacl: *mut ACL = std::ptr::null_mut();
                let err = SetEntriesInAclW(1, &entry, dacl, &mut new_dacl);
                LocalFree(sd as _);
                if err != ERROR_SUCCESS {
                    return Err(Error::msg(format!("window station access: error {err}")));
                }
                let err = SetSecurityInfo(station, SE_WINDOW_OBJECT, DACL_SECURITY_INFORMATION, std::ptr::null_mut(), std::ptr::null_mut(), new_dacl, std::ptr::null());
                LocalFree(new_dacl as _);
                if err != ERROR_SUCCESS {
                    return Err(Error::msg(format!("window station access: error {err}")));
                }
                Ok(())
            })
        }
    }

    /// Watches for the programs a game starts, to catch the links it wants
    /// opened. rundll32 only lives for a moment, so Windows is asked to
    /// announce each new program rather than Peak looking around for them.
    mod links {
        use super::*;
        use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, UNICODE_STRING};
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectAssociateCompletionPortInformation, SetInformationJobObject, JOBOBJECT_ASSOCIATE_COMPLETION_PORT,
        };
        use windows_sys::Win32::System::IO::{CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED};
        use windows_sys::Win32::System::Threading::{GetCurrentThread, OpenProcess, SetThreadPriority, PROCESS_QUERY_LIMITED_INFORMATION, THREAD_PRIORITY_HIGHEST};

        const JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO: u32 = 4;
        const JOB_OBJECT_MSG_NEW_PROCESS: u32 = 6;
        const PROCESS_COMMAND_LINE_INFORMATION: i32 = 60;

        #[link(name = "ntdll")]
        unsafe extern "system" {
            fn NtQueryInformationProcess(process: HANDLE, class: i32, info: *mut core::ffi::c_void, len: u32, needed: *mut u32) -> i32;
        }

        /// Handles may be used from any thread.
        struct Watch {
            job: Owned,
            port: Owned,
        }
        unsafe impl Send for Watch {}

        /// Start watching a game that hasn't run yet. Without it (Windows
        /// said no) the game still works; its links just don't open.
        pub fn watch(process: HANDLE) -> tokio::sync::mpsc::Receiver<String> {
            let (tx, rx) = tokio::sync::mpsc::channel(8);
            let watch = unsafe {
                let port = CreateIoCompletionPort(INVALID_HANDLE_VALUE, std::ptr::null_mut(), 0, 1);
                if port.is_null() {
                    return rx;
                }
                let port = Owned(port);
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return rx;
                }
                let job = Owned(job);
                let info = JOBOBJECT_ASSOCIATE_COMPLETION_PORT { CompletionKey: std::ptr::null_mut(), CompletionPort: port.0 };
                let size = std::mem::size_of_val(&info) as u32;
                if SetInformationJobObject(job.0, JobObjectAssociateCompletionPortInformation, &info as *const _ as *const _, size) == 0 || AssignProcessToJobObject(job.0, process) == 0 {
                    return rx;
                }
                Watch { job, port }
            };
            std::thread::spawn(move || {
                let watch = watch;
                // A busy game mustn't keep this waiting until rundll32 is gone.
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
                loop {
                    let (mut msg, mut key, mut value) = (0u32, 0usize, std::ptr::null_mut::<OVERLAPPED>());
                    if unsafe { GetQueuedCompletionStatus(watch.port.0, &mut msg, &mut key, &mut value, INFINITE) } == 0 {
                        break;
                    }
                    match msg {
                        JOB_OBJECT_MSG_NEW_PROCESS => {
                            if let Some(link) = command_line(value as usize as u32).and_then(|c| link_in_command(&c)) {
                                let _ = tx.try_send(link);
                            }
                        }
                        JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO => break,
                        _ => {}
                    }
                }
                drop(watch.job);
            });
            rx
        }

        fn command_line(pid: u32) -> Option<String> {
            unsafe {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if h.is_null() {
                    return None;
                }
                let h = Owned(h);
                // u64s, so the UNICODE_STRING at the start is aligned.
                let mut buf = vec![0u64; 1024];
                for _ in 0..2 {
                    let mut needed = 0u32;
                    if NtQueryInformationProcess(h.0, PROCESS_COMMAND_LINE_INFORMATION, buf.as_mut_ptr() as *mut _, (buf.len() * 8) as u32, &mut needed) >= 0 {
                        let s = &*(buf.as_ptr() as *const UNICODE_STRING);
                        if s.Buffer.is_null() {
                            return None;
                        }
                        return Some(String::from_utf16_lossy(std::slice::from_raw_parts(s.Buffer, s.Length as usize / 2)));
                    }
                    if needed as usize <= buf.len() * 8 {
                        return None;
                    }
                    buf = vec![0u64; needed as usize / 8 + 1];
                }
                None
            }
        }
    }

    struct Running {
        handle: Owned,
        _cursor: cursor::Grant,
    }

    /// A running protected game.
    #[derive(Clone)]
    pub struct Process(Arc<Running>);

    impl Process {
        /// Wait for the game to close; its exit code.
        pub async fn wait(&self) -> Option<i32> {
            let h = self.0.clone();
            tokio::task::spawn_blocking(move || unsafe {
                WaitForSingleObject(h.handle.0, INFINITE);
                let mut code = 0u32;
                (GetExitCodeProcess(h.handle.0, &mut code) != 0).then_some(code as i32)
            })
            .await
            .ok()
            .flatten()
        }

        pub fn kill(&self) {
            unsafe { TerminateProcess(self.0.handle.0, 1) };
        }
    }

    fn pipe() -> Result<(Owned, Owned)> {
        let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: std::ptr::null_mut(), bInheritHandle: 1 };
        let (mut r, mut w): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
        if unsafe { CreatePipe(&mut r, &mut w, &sa, 0) } == 0 {
            return Err(last_error("pipe"));
        }
        Ok((Owned(r), Owned(w)))
    }

    /// Start `program` inside the container with access to only `access`.
    pub async fn spawn(paths: &Paths, program: &Path, args: &[String], env: &[(String, String)], cwd: &Path, access: &Access) -> Result<Spawned> {
        let (paths, program, args, env, cwd, access) = (paths.clone(), program.to_path_buf(), args.to_vec(), env.to_vec(), cwd.to_path_buf(), access.clone());
        tokio::task::spawn_blocking(move || spawn_blocking(&paths, &program, &args, &env, &cwd, &access)).await.map_err(|e| Error::msg(e.to_string()))?
    }

    fn spawn_blocking(paths: &Paths, program: &Path, args: &[String], env: &[(String, String)], cwd: &Path, access: &Access) -> Result<Spawned> {
        let sid = container_sid()?;
        let dirs: Vec<PathBuf> = access.read.iter().chain(&access.write).cloned().collect();
        if !missing_ok(sid.0, &dirs).is_empty() {
            return Err(Error::msg(
                "Protected play needs a one-time OK from Windows first. Open Settings, then Protected play, and press Set up (or switch protection off for this instance).",
            ));
        }
        make_dirs(paths, access)?;
        grant_all(paths, sid.0, access)?;
        // Before the game starts, so it can hold the mouse from the first frame.
        let cursor = cursor::Grant::take();

        // No network capabilities: Windows keeps the game off every network.
        let wanted: &[&str] = if access.network { CAPABILITIES } else { &[] };
        let caps: Vec<LocalSid> = wanted.iter().chain(&[cursor::CAPABILITY]).map(|s| string_sid(s)).collect::<Result<_>>()?;
        let mut cap_attrs: Vec<SID_AND_ATTRIBUTES> = caps.iter().map(|c| SID_AND_ATTRIBUTES { Sid: c.0, Attributes: SE_GROUP_ENABLED }).collect();
        // Windows refuses an empty list that isn't null.
        let cap_ptr = if cap_attrs.is_empty() { std::ptr::null_mut() } else { cap_attrs.as_mut_ptr() };
        let security = SECURITY_CAPABILITIES { AppContainerSid: sid.0, Capabilities: cap_ptr, CapabilityCount: cap_attrs.len() as u32, Reserved: 0 };

        // The game's ends of the pipes are inherited; ours aren't.
        let (in_r, in_w) = pipe()?;
        let (out_r, out_w) = pipe()?;
        let (err_r, err_w) = pipe()?;
        for h in [&in_w, &out_r, &err_r] {
            unsafe { SetHandleInformation(h.0, HANDLE_FLAG_INHERIT, 0) };
        }
        drop(in_w); // nothing is typed into the game
        let inherit = [in_r.0, out_w.0, err_w.0];

        unsafe {
            let mut size = 0usize;
            InitializeProcThreadAttributeList(std::ptr::null_mut(), 2, 0, &mut size);
            let mut list_buf = vec![0u8; size];
            let list = list_buf.as_mut_ptr() as *mut core::ffi::c_void;
            if InitializeProcThreadAttributeList(list, 2, 0, &mut size) == 0 {
                return Err(last_error("attribute list"));
            }
            let ok = UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                &security as *const _ as *const _,
                std::mem::size_of::<SECURITY_CAPABILITIES>(),
                std::ptr::null_mut(),
                std::ptr::null(),
            ) != 0
                && UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                    inherit.as_ptr() as *const _,
                    std::mem::size_of_val(&inherit),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                ) != 0;
            if !ok {
                DeleteProcThreadAttributeList(list);
                return Err(last_error("attributes"));
            }

            let mut si: STARTUPINFOEXW = std::mem::zeroed();
            si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            si.StartupInfo.hStdInput = in_r.0;
            si.StartupInfo.hStdOutput = out_w.0;
            si.StartupInfo.hStdError = err_w.0;
            si.lpAttributeList = list;

            let mut line = quote_arg(&program.to_string_lossy());
            for a in args {
                line.push(' ');
                line.push_str(&quote_arg(a));
            }
            let mut line = wide(&line);
            // Environment block: KEY=value\0...\0\0, sorted the way Windows expects.
            let mut sorted = env.to_vec();
            sorted.sort_by_key(|(k, _)| k.to_uppercase());
            let mut block: Vec<u16> = Vec::new();
            for (k, v) in &sorted {
                block.extend(OsStr::new(&format!("{k}={v}")).encode_wide());
                block.push(0);
            }
            block.push(0);
            let cwd = wide(cwd);

            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            let created = CreateProcessW(
                std::ptr::null(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW | CREATE_SUSPENDED,
                block.as_ptr() as *const _,
                cwd.as_ptr(),
                &si.StartupInfo,
                &mut pi,
            );
            DeleteProcThreadAttributeList(list);
            if created == 0 {
                return Err(Error::msg(format!("Couldn't start the game in protected play: {}", std::io::Error::last_os_error())));
            }
            // Watched from before its first instruction, then let go.
            let links = links::watch(pi.hProcess);
            let resumed = ResumeThread(pi.hThread);
            let problem = std::io::Error::last_os_error();
            CloseHandle(pi.hThread);
            if resumed == u32::MAX {
                TerminateProcess(pi.hProcess, 1);
                CloseHandle(pi.hProcess);
                return Err(Error::msg(format!("Couldn't start the game in protected play: {problem}")));
            }
            drop((in_r, out_w, err_w));

            let take = |h: Owned| {
                let raw = h.0;
                std::mem::forget(h);
                Box::new(tokio::fs::File::from_std(std::fs::File::from_raw_handle(raw as _))) as Box<dyn tokio::io::AsyncRead + Send + Unpin>
            };
            Ok(Spawned { pid: pi.dwProcessId, stdout: take(out_r), stderr: take(err_r), process: Process(Arc::new(Running { handle: Owned(pi.hProcess), _cursor: cursor })), links })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_like_windows_splits() {
        assert_eq!(quote_arg("plain"), "plain");
        assert_eq!(quote_arg("has space"), "\"has space\"");
        assert_eq!(quote_arg(""), "\"\"");
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_arg(r"C:\Program Files\Java\"), r#""C:\Program Files\Java\\""#);
        assert_eq!(quote_arg(r"C:\no\spaces\"), r"C:\no\spaces\");
    }

    #[test]
    fn finds_links_the_game_opens() {
        let find = |s: &str| link_in_command(s);
        assert_eq!(find("rundll32 url.dll,FileProtocolHandler https://a.com/x?a=1&b=2").as_deref(), Some("https://a.com/x?a=1&b=2"));
        assert_eq!(find(r#""C:\Windows\System32\rundll32.exe" url.dll,FileProtocolHandler "https://a.com/x y""#).as_deref(), Some("https://a.com/x y"));
        assert_eq!(find("rundll32 url.dll,FileProtocolHandler"), None);
        assert_eq!(find("rundll32 shell32.dll,Control_RunDLL"), None);
        assert_eq!(find("cmd /c echo url.dll,FileProtocolHandler https://a.com"), None);
    }

    #[test]
    fn only_opens_ordinary_web_pages() {
        assert_eq!(safe_link("https://www.apollonetwork.org/servers/rlcraft").as_deref(), Some("https://www.apollonetwork.org/servers/rlcraft"));
        assert!(safe_link("http://example.com:8080/a?b=c#d").is_some());
        for bad in [
            "file:///C:/Windows/System32/calc.exe",
            r"C:\Windows\System32\calc.exe",
            r"\\evil.com\share\x.exe",
            "ms-settings:privacy",
            "steam://run/440",
            "javascript:alert(1)",
            "http://localhost:1420/",
            "http://127.0.0.1/",
            "http://0x7f.1/",
            "http://2130706433/",
            "http://192.168.1.1/admin",
            "http://[::1]/",
            "http://router/",
            "http://nas.local/",
            "http://localhost./",
            "https://google.com@evil.com/",
            "",
        ] {
            assert_eq!(safe_link(bad), None, "{bad}");
        }
        assert_eq!(safe_link(&format!("https://a.com/{}", "x".repeat(3000))), None);
    }

    #[test]
    fn limits_how_many_links_open() {
        let (mut limit, start) = (LinkLimit::default(), std::time::Instant::now());
        assert_eq!((0..8).filter(|_| limit.allow(start)).count(), 5);
        assert!(limit.allow(start + std::time::Duration::from_secs(61)));
    }

    /// Opens links from inside the container the two ways Minecraft does, many
    /// times over, and checks Peak hears of every one (nothing is opened).
    /// PEAK_LINK_PROBE is a folder with a compiled P.class, PEAK_LINK_JRE a
    /// Java to run it with; see java8/P.java.
    #[cfg(windows)]
    #[tokio::test]
    #[ignore]
    async fn hears_links_from_a_protected_game() {
        use tokio::io::AsyncReadExt;
        let (Ok(probe), Ok(jre)) = (std::env::var("PEAK_LINK_PROBE"), std::env::var("PEAK_LINK_JRE")) else { return };
        let root = std::env::temp_dir().join(format!("peak-link-test-{}", std::process::id()));
        let paths = Paths { root: root.clone() };
        let (work, home) = (root.join("work"), root.join("jre"));
        std::fs::create_dir_all(&work).unwrap();
        std::fs::copy(Path::new(&probe).join("P.class"), work.join("P.class")).unwrap();
        std::process::Command::new("robocopy").arg(&jre).arg(&home).args(["/E", "/NFL", "/NDL", "/NJH", "/NJS"]).status().unwrap();
        let java = home.join("bin").join("java.exe");
        let opener = java8_opener(&paths, &java);
        let mut access = Access { read: vec![home.clone()], write: vec![work.clone()], network: true };
        access.read.extend(opener.clone());
        let env = environment(&paths, "test", std::env::vars(), &[]);
        let mut args = java_args(&paths, "test", opener.as_deref(), &[]);
        let how = if opener.is_some() { "awt" } else { "dll" };
        args.extend(["-cp", ".", "P", how, "100"].iter().map(|s| s.to_string()));
        let mut sp = spawn(&paths, &java, &args, &env, &work, &access).await.unwrap();
        let mut links = sp.links;
        let heard = tokio::spawn(async move {
            let mut all = vec![];
            while let Some(l) = links.recv().await {
                all.push(l);
            }
            all
        });
        let mut out = String::new();
        sp.stdout.read_to_string(&mut out).await.unwrap();
        sp.stderr.read_to_string(&mut out).await.unwrap();
        let heard = heard.await.unwrap();
        drop(sp.process);
        revoke_all(&paths).await.unwrap();
        let _ = std::fs::remove_dir_all(&root);
        println!("{how}: heard {} of 100; {out}", heard.len());
        assert_eq!(heard.len(), 100, "{out}");
        assert!(heard.iter().all(|l| l.starts_with("https://example.com/peak?a=1&n=")), "{heard:?}");
    }

    #[cfg(windows)]
    #[test]
    fn offers_refused_folders_but_never_private_ones() {
        let home = PathBuf::from(std::env::var("USERPROFILE").unwrap());
        let paths = Paths { root: home.join("AppData").join("Roaming").join("PeakTest") };
        let game = paths.root.join("instances").join("a");
        let mut w = RefusedFolders::new(&paths, &game, &[ExtraFolder { path: r"D:\Allowed".into(), write: false }]);
        let line = |p: &Path| format!("java.nio.file.AccessDeniedException: {}", p.display());

        let schem = home.join("Documents").join("Schematics");
        assert_eq!(w.check(&line(&schem.join("house.schem"))), Some(schem.clone()));
        assert_eq!(w.check(&line(&schem.join("barn.schem"))), None, "only offered once");
        assert_eq!(
            w.check(r"java.io.FileNotFoundException: D:\Recordings\clip.mp4 (Access is denied)"),
            Some(PathBuf::from(r"D:\Recordings"))
        );
        // Private or too-broad places, Peak's own folders and allowed ones.
        assert_eq!(w.check(&line(&home.join("AppData").join("Local").join("Google").join("x.db"))), None);
        assert_eq!(w.check(&line(&home.join(".ssh").join("id_rsa"))), None);
        assert_eq!(w.check(&line(&home)), None);
        assert_eq!(w.check(&line(home.parent().unwrap())), None);
        assert_eq!(w.check(r"java.nio.file.AccessDeniedException: C:\"), None);
        assert_eq!(w.check(&line(&game.join("mods").join("x.jar"))), None);
        assert_eq!(w.check(r"java.nio.file.AccessDeniedException: D:\Allowed\sub"), None);
        assert_eq!(w.check("[Render thread/INFO]: nothing to see"), None);
    }

    fn sample_access(network: bool) -> Access {
        Access {
            read: vec![PathBuf::from("/data/peak/libraries")],
            write: vec![PathBuf::from("/data/peak/instances/a"), PathBuf::from("/data/peak/libraries/skins/x")],
            network,
        }
    }

    #[test]
    fn bubblewrap_hides_personal_places_and_puts_the_game_back() {
        let hidden = private_places(Some(Path::new("/var/home/player")), false);
        assert!(hidden.contains(&PathBuf::from("/home")) && hidden.contains(&PathBuf::from("/var/home/player")));
        let args = bwrap_args(
            &sample_access(false),
            &hidden,
            |p| p != Path::new("/run/media"),
            &[PathBuf::from("/tmp/.X11-unix")],
            Path::new("/data/peak/instances/a"),
            Path::new("/usr/bin/java"),
            &["-jar".into(), "x.jar".into()],
        );
        let at = |a: &str, b: &str| args.windows(2).position(|w| w[0] == a && w[1] == b);
        let tmpfs_home = at("--tmpfs", "/home").unwrap();
        assert!(at("--tmpfs", "/run/media").is_none(), "missing places are skipped");
        let ro = at("--ro-bind-try", "/data/peak/libraries").unwrap();
        let rw = at("--bind-try", "/data/peak/libraries/skins/x").unwrap();
        assert!(at("--ro-bind", "/").unwrap() < tmpfs_home && tmpfs_home < ro && ro < rw, "{args:?}");
        assert!(at("--bind-try", "/data/peak/instances/a").is_some());
        assert!(args.contains(&"--unshare-net".to_string()));
        assert_eq!(&args[args.len() - 4..], ["--", "/usr/bin/java", "-jar", "x.jar"]);
        let online = bwrap_args(&sample_access(true), &hidden, |_| true, &[], Path::new("/"), Path::new("/j"), &[]);
        assert!(!online.contains(&"--unshare-net".to_string()));
    }

    #[test]
    fn mac_profile_blocks_writes_and_personal_files() {
        let mut access = sample_access(false);
        access.write.push(PathBuf::from(r#"/Users/p/odd "name""#));
        let p = macos_profile(&access, &private_places(Some(Path::new("/Users/p")), true));
        let deny_read = p.find("(deny file-read* (subpath \"/Users\") (subpath \"/Volumes\"))").unwrap();
        let allow_write = p.find("(allow file-read* file-write* (subpath \"/data/peak/instances/a\")").unwrap();
        assert!(p.find("(deny file-write*)").unwrap() < allow_write && deny_read < allow_write, "{p}");
        assert!(p.contains(r#"(subpath "/Users/p/odd \"name\"")"#), "{p}");
        assert!(p.contains("(deny network-outbound"));
        assert!(!macos_profile(&sample_access(true), &[]).contains("network"));
    }

    #[cfg(unix)]
    #[test]
    fn notices_folders_hidden_by_the_sandbox() {
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let paths = Paths { root: home.join(".local/share/peak-test") };
        let game = paths.root.join("instances").join("a");
        let mut w = RefusedFolders::new(&paths, &game, &[]);
        let schem = home.join("Schematics");
        let line = format!("java.nio.file.NoSuchFileException: {}", schem.join("house.schem").display());
        assert_eq!(w.check(&line), Some(schem));
        assert_eq!(w.check("java.nio.file.FileSystemException: /opt/recordings/a.mp4: Read-only file system"), Some(PathBuf::from("/opt/recordings")));
        // Missing files elsewhere are just missing.
        assert_eq!(w.check("java.nio.file.NoSuchFileException: /opt/other/x.txt"), None);
        assert_eq!(w.check(&format!("java.io.FileNotFoundException: {} (No such file or directory)", home.join(".config/google-chrome/x").display())), None);
    }

    /// A real sandboxed process on Linux and macOS (runs in CI there): it can
    /// read its own folder, not a file next to it, and offline means offline.
    #[cfg(unix)]
    #[tokio::test]
    async fn sandboxed_process_only_sees_its_own_folders() {
        use tokio::io::AsyncReadExt;
        if let Err(why) = available() {
            eprintln!("skipped: {why}");
            return;
        }
        let home = PathBuf::from(std::env::var("HOME").unwrap());
        let root = home.join(format!("peak-sandbox-test-{}", std::process::id()));
        let paths = Paths { root: root.join("peak") };
        let allowed = root.join("allowed");
        let hidden = root.join("hidden");
        std::fs::create_dir_all(&allowed).unwrap();
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(allowed.join("a.txt"), "allowed-ok").unwrap();
        std::fs::write(hidden.join("b.txt"), "hidden-leaked").unwrap();
        let env = environment(&paths, "test", std::env::vars(), &[]);
        let access = Access { read: vec![], write: vec![allowed.clone()], network: false };
        let run = |script: String| {
            let (paths, env, allowed, access) = (paths.clone(), env.clone(), allowed.clone(), access.clone());
            async move {
                let args = ["-c".to_string(), script];
                let mut sp = spawn(&paths, Path::new("/bin/sh"), &args, &env, &allowed, &access).await.unwrap();
                let mut out = String::new();
                sp.stdout.read_to_string(&mut out).await.unwrap();
                sp.stderr.read_to_string(&mut out).await.unwrap();
                (sp.process.wait().await, out)
            }
        };
        let (_, out) = run(format!("cat '{}'", allowed.join("a.txt").display())).await;
        assert!(out.contains("allowed-ok"), "{out}");
        let (_, out) = run(format!("cat '{}'", hidden.join("b.txt").display())).await;
        assert!(!out.contains("hidden-leaked"), "{out}");
        let (code, _) = run(format!("echo x > '{}'", hidden.join("new.txt").display())).await;
        assert_ne!(code, Some(0));
        assert!(!hidden.join("new.txt").exists());
        let (code, out) = run(format!("echo y > '{}' && echo wrote", allowed.join("new.txt").display())).await;
        assert_eq!(code, Some(0), "{out}");
        let (code, out) = run("curl -sS -m 8 -o /dev/null https://example.com".into()).await;
        assert_ne!(code, Some(0), "offline game reached the internet: {out}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_new_mod_from_elsewhere_protects_the_instance() {
        use super::super::{instances, settings::Settings};
        let root = std::env::temp_dir().join(format!("peak-newmods-{}", uuid::Uuid::new_v4()));
        let paths = Paths::new(root.clone());
        let settings = Settings { protection_new_mods: true, ..Settings::default() };
        assert!(!Settings::default().protection_new_mods, "off unless the player turns it on");
        assert_eq!(Settings::default().protection, "off");
        let mut inst = instances::create(&paths, "New mods", "1.21.4", "fabric", Some("0.16.9".into())).await.unwrap();
        let mods = instances::game_dir(&paths, &inst.id).join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("old.jar"), b"not really a jar").unwrap();

        // First look just remembers what's there.
        assert_eq!(check_new_mods(&paths, &mut inst, &settings).await, None);
        assert_eq!(inst.protection, None);
        assert_eq!(check_new_mods(&paths, &mut inst, &settings).await, None);

        std::fs::write(mods.join("sketchy.jar"), b"not really a jar").unwrap();
        assert_eq!(check_new_mods(&paths, &mut inst, &settings).await.as_deref(), Some("sketchy.jar"));
        assert_eq!(inst.protection.as_deref(), Some("on"));

        // A player who picked Normal keeps it.
        inst.protection = Some("off".into());
        std::fs::write(mods.join("another.jar"), b"not really a jar").unwrap();
        assert_eq!(check_new_mods(&paths, &mut inst, &settings).await, None);
        assert_eq!(inst.protection.as_deref(), Some("off"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn environment_points_home_away_and_drops_secrets() {
        let paths = Paths { root: PathBuf::from("/peak") };
        let base = vec![
            ("PATH".to_string(), "/bin".to_string()),
            ("GITHUB_TOKEN".to_string(), "x".to_string()),
            ("userprofile".to_string(), "/home/real".to_string()),
            ("Some_Api_Key".to_string(), "y".to_string()),
        ];
        let env = environment(&paths, "a", base.into_iter(), &[("MESA_GL_VERSION_OVERRIDE".into(), "4.5".into())]);
        let get = |k: &str| env.iter().find(|(x, _)| x.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone());
        assert_eq!(get("PATH").as_deref(), Some("/bin"));
        assert!(get("GITHUB_TOKEN").is_none() && get("Some_Api_Key").is_none());
        assert_eq!(env.iter().filter(|(k, _)| k.eq_ignore_ascii_case("USERPROFILE")).count(), 1);
        assert!(get("USERPROFILE").unwrap().contains("protection"));
        assert_eq!(get("MESA_GL_VERSION_OVERRIDE").as_deref(), Some("4.5"));
    }
    /// Runs a real process in the container: it can read a folder it was
    /// given and can't read one next to it. `cargo test -- --ignored protect`
    #[cfg(windows)]
    #[tokio::test]
    #[ignore]
    async fn protected_process_only_sees_granted_folders() {
        use tokio::io::AsyncReadExt;
        let root = std::env::temp_dir().join(format!("peak-protect-test-{}", std::process::id()));
        let paths = Paths { root: root.clone() };
        let allowed = root.join("allowed");
        let hidden = root.join("hidden");
        std::fs::create_dir_all(&allowed).unwrap();
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(allowed.join("a.txt"), "allowed-ok").unwrap();
        std::fs::write(hidden.join("b.txt"), "hidden-leaked").unwrap();

        let cmd = PathBuf::from(std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into()));
        let access = Access { read: vec![], write: vec![allowed.clone()], network: false };
        let env = environment(&paths, "test", std::env::vars(), &[]);
        let run = |file: PathBuf| {
            let (paths, cmd, env, allowed, access) = (paths.clone(), cmd.clone(), env.clone(), allowed.clone(), access.clone());
            async move {
                let args = ["/c".to_string(), "type".to_string(), file.to_string_lossy().into_owned()];
                let mut sp = spawn(&paths, &cmd, &args, &env, &allowed, &access).await.unwrap();
                let mut out = String::new();
                sp.stdout.read_to_string(&mut out).await.unwrap();
                sp.stderr.read_to_string(&mut out).await.unwrap();
                sp.process.wait().await;
                out
            }
        };
        let out = run(allowed.join("a.txt")).await + &run(hidden.join("b.txt")).await;
        revoke_all(&paths).await.unwrap();
        assert!(load_grants(&paths).is_empty());
        let _ = std::fs::remove_dir_all(&root);
        println!("{out}");
        assert!(out.contains("allowed-ok"), "{out}");
        assert!(!out.contains("hidden-leaked"), "{out}");
        assert!(out.contains("denied"), "{out}");
    }
    /// Run inside the container by the test below: a window in front, like
    /// the game's, then moves and holds the cursor and says whether it worked.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn cursor_probe() {
        use windows_sys::Win32::Foundation::{POINT, RECT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            ClipCursor, CreateWindowExW, DestroyWindow, DispatchMessageW, GetCursorPos, GetForegroundWindow, PeekMessageW, SetCursorPos, SetForegroundWindow, MSG, PM_REMOVE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        };
        if std::env::var("PEAK_CURSOR_PROBE").is_err() {
            return;
        }
        unsafe {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let title: Vec<u16> = "Peak cursor test\0".encode_utf16().collect();
            let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 200, 200, 320, 200, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            SetForegroundWindow(hwnd);
            let mut msg: MSG = std::mem::zeroed();
            for _ in 0..20 {
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            let front = GetForegroundWindow() == hwnd;

            let mut start = POINT { x: 0, y: 0 };
            GetCursorPos(&mut start);
            let (x, y) = (start.x + 7, start.y + 5);
            let set = SetCursorPos(x, y) != 0;
            let mut now = POINT { x: 0, y: 0 };
            GetCursorPos(&mut now);
            SetCursorPos(start.x, start.y);
            let r = RECT { left: start.x - 50, top: start.y - 50, right: start.x + 50, bottom: start.y + 50 };
            let clip = ClipCursor(&r) != 0;
            ClipCursor(std::ptr::null());
            DestroyWindow(hwnd);
            println!("PROBE front={front} set={set} moved={} clip={clip}", now.x == x && now.y == y);
        }
    }
    /// Minecraft 1.12 and older (LWJGL 2) turns the camera by putting the
    /// cursor back in the middle of the window. If a protected game can't,
    /// the camera spins. Needs a desktop, and moves the mouse a few pixels.
    /// `cargo test --lib -- --ignored --nocapture protected_game_can_move`
    #[cfg(windows)]
    #[tokio::test]
    #[ignore]
    async fn protected_game_can_move_the_cursor() {
        use tokio::io::AsyncReadExt;
        let root = std::env::temp_dir().join(format!("peak-cursor-test-{}", std::process::id()));
        let paths = Paths { root: root.clone() };
        let work = root.join("work");
        // A copy of this test program somewhere the container can be given
        // without an OK from Windows.
        let bin = root.join("bin");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("probe.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        // Offline, which also checks a game with no network starts at all.
        let access = Access { read: vec![bin.clone()], write: vec![work.clone()], network: false };
        let env = environment(&paths, "test", std::env::vars(), &[("PEAK_CURSOR_PROBE".into(), "1".into())]);
        let args: Vec<String> = ["--exact", "launcher::protect::tests::cursor_probe", "--ignored", "--nocapture"].iter().map(|s| s.to_string()).collect();
        let mut sp = spawn(&paths, &exe, &args, &env, &work, &access).await.unwrap();
        let mut out = String::new();
        sp.stdout.read_to_string(&mut out).await.unwrap();
        sp.stderr.read_to_string(&mut out).await.unwrap();
        sp.process.wait().await;
        let cap = win::string_sid(win::cursor::CAPABILITY).unwrap();
        let sid = win::container_sid().unwrap();
        let while_running = win::cursor::allowed(cap.0);
        drop(sp);
        let after = win::cursor::allowed(cap.0);
        // Nothing may name the container itself (see the cursor module).
        assert!(!win::cursor::allowed(sid.0));
        revoke_all(&paths).await.unwrap();
        let _ = std::fs::remove_dir_all(&root);
        println!("{out}");
        assert!(out.contains("front=true"), "the test window didn't come to the front: {out}");
        assert!(out.contains("moved=true") && out.contains("clip=true"), "{out}");
        assert!(while_running, "a running game should be allowed to move the cursor");
        assert!(!after, "the right should go when the game closes");
    }
    /// A right left on the desktop session by a Peak that was killed mid-game
    /// is gone after the next start. Changes the desktop's permissions for a
    /// moment. `cargo test --lib -- --ignored clears_old_cursor_grant`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn clears_old_cursor_grant() {
        let sid = win::container_sid().unwrap();
        win::cursor::leave_old_grant();
        assert!(win::cursor::allowed(sid.0));
        clear_cursor_grants(true);
        assert!(!win::cursor::allowed(sid.0));
    }

    /// Starts real Minecraft 1.21.4 with protected play, from a test folder
    /// holding a copy of the game files, and waits for the title screen.
    /// PEAK_LIVE_ROOT=<folder> cargo test --lib -- --ignored --nocapture protected_minecraft
    #[cfg(windows)]
    #[tokio::test]
    #[ignore]
    async fn protected_minecraft_reaches_title_screen() {
        use super::super::{accounts, instances, launch, settings::Settings, versions};
        use tokio::io::AsyncBufReadExt;
        let Ok(root) = std::env::var("PEAK_LIVE_ROOT") else { return };
        let paths = Paths { root: root.into() };
        std::fs::write(paths.accounts_file(), "not for mods").unwrap();
        let settings = Settings::default();
        let mut inst = instances::create(&paths, "Protected test", "1.21.4", "vanilla", None).await.unwrap();
        inst.installed = true;
        inst.version_id = Some("1.21.4".into());
        let version = versions::resolve(&paths, "1.21.4").await.unwrap();
        let account = accounts::Account {
            id: "00000000000000000000000000000000".into(),
            username: "PeakTester".into(),
            kind: accounts::AccountKind::Offline,
            access_token: None,
            refresh_token: None,
            expires_at: None,
            unopened: None,
        };
        let plan = launch::plan(&paths, &inst, &version, &account, &settings).await.unwrap();
        let args = java_args(&paths, &inst.id, None, &plan.java_args);
        let access = access_for(&paths, &inst.id, &plan.game_dir, &plan.java, &[], true);
        let env = environment(&paths, &inst.id, std::env::vars(), &plan.env);
        let sp = spawn(&paths, &plan.java, &args, &env, &plan.game_dir, &access).await.unwrap();
        println!("started pid {}", sp.pid);

        let mut out = tokio::io::BufReader::new(sp.stdout).lines();
        let mut err = tokio::io::BufReader::new(sp.stderr).lines();
        let mut title = false;
        let mut denied = Vec::new();
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(180);
        loop {
            let line = tokio::select! {
                l = out.next_line() => l,
                l = err.next_line() => l,
                _ = tokio::time::sleep_until(deadline) => break,
            };
            let Ok(Some(line)) = line else { break };
            println!("| {line}");
            if line.contains("AccessDenied") || line.contains("Access is denied") {
                denied.push(line.clone());
            }
            // The title screen's music and textures are loaded.
            if line.contains("Sound engine started") || line.contains("Created: 1024x") {
                title = true;
                tokio::time::sleep(std::time::Duration::from_secs(8)).await;
                break;
            }
        }
        sp.process.kill();
        let code = sp.process.wait().await;
        println!("exit {code:?}");
        let wrote_logs = plan.game_dir.join("logs").join("latest.log").exists();
        revoke_all(&paths).await.unwrap();
        let _ = std::fs::remove_dir_all(paths.instance(&inst.id));
        assert!(title, "the game didn't reach the title screen");
        assert!(wrote_logs, "the game couldn't write its own log");
        println!("access denied lines: {}", denied.len());
    }
}
