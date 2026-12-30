//! Joining a server straight from Peak on Minecraft 1.12.2 with the Universal
//! Tweaks mod left "Logging in..." on the screen after the world had loaded.
//!
//! The mod's loading sound expects the main menu to have been shown first. A
//! direct join skips the menu, so the mod fails each time a screen closes and
//! the game never gets to close it. The sound is switched off in the mod's
//! config for that launch, and put back when the game closes. What it was is
//! kept in the instance folder, so it's also put back if Peak was closed first.

use std::path::{Path, PathBuf};

const CONFIG: &str = "Universal Tweaks - Tweaks.cfg";
const OFF: &str = "NOTHING";

fn config(game: &Path) -> PathBuf {
    game.join("config").join(CONFIG)
}

fn saved(instance: &Path) -> PathBuf {
    instance.join("load-sound.txt")
}

/// Where the sound's mode is in the config: the text after `S:"[1] Mode"=` in
/// the "load sounds" section.
fn mode_at(text: &str) -> Option<std::ops::Range<usize>> {
    let section = text.find("\"load sounds\" {")?;
    let end = section + text[section..].find('}')?;
    let key = "S:\"[1] Mode\"=";
    let from = section + text[section..end].find(key)? + key.len();
    let to = from + text[from..end].find(['\r', '\n'])?;
    Some(from..to)
}

/// Switch the sound off for a direct join. True if it was on.
pub fn before_join(instance: &Path, game: &Path) -> std::io::Result<bool> {
    let Ok(mut text) = std::fs::read_to_string(config(game)) else { return Ok(false) };
    let Some(at) = mode_at(&text) else { return Ok(false) };
    let was = text[at.clone()].to_string();
    if was.trim() == OFF {
        return Ok(false);
    }
    std::fs::write(saved(instance), &was)?;
    text.replace_range(at, OFF);
    std::fs::write(config(game), text)?;
    Ok(true)
}

/// Put the sound back the way it was, unless it has been changed since.
pub fn restore(instance: &Path, game: &Path) -> std::io::Result<()> {
    let Ok(was) = std::fs::read_to_string(saved(instance)) else { return Ok(()) };
    if let Ok(mut text) = std::fs::read_to_string(config(game)) {
        if let Some(at) = mode_at(&text).filter(|at| text[at.clone()].trim() == OFF) {
            text.replace_range(at, &was);
            std::fs::write(config(game), text)?;
        }
    }
    std::fs::remove_file(saved(instance))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(mode: &str) -> String {
        format!(
            "misc {{\r\n    \"other\" {{\r\n        S:\"[1] Mode\"=KEEP\r\n    }}\r\n\r\n    \"load sounds\" {{\r\n        # Valid values:\r\n        # NOTHING\r\n        S:\"[1] Mode\"={mode}\r\n\r\n        S:\"[2] Minecraft Loaded Sounds\" <\r\n            a:b;1.0;0.3\r\n         >\r\n    }}\r\n}}\r\n"
        )
    }

    #[test]
    fn switches_the_sound_off_and_back() {
        let inst = std::env::temp_dir().join(format!("peak-joinfix-{}", uuid::Uuid::new_v4()));
        let game = inst.join("minecraft");
        std::fs::create_dir_all(game.join("config")).unwrap();
        let read = || std::fs::read_to_string(config(&game)).unwrap();

        // Without the mod there's nothing to do.
        assert!(!before_join(&inst, &game).unwrap());
        restore(&inst, &game).unwrap();
        assert!(!config(&game).exists() && !saved(&inst).exists());

        std::fs::write(config(&game), cfg("MINECRAFT_AND_WORLD")).unwrap();
        assert!(before_join(&inst, &game).unwrap());
        assert_eq!(read(), cfg("NOTHING"));
        // A second time doesn't forget what it was.
        assert!(!before_join(&inst, &game).unwrap());
        restore(&inst, &game).unwrap();
        assert_eq!(read(), cfg("MINECRAFT_AND_WORLD"));
        assert!(!saved(&inst).exists());

        // Changed while playing (or by a pack update): left alone.
        before_join(&inst, &game).unwrap();
        std::fs::write(config(&game), cfg("WORLD")).unwrap();
        restore(&inst, &game).unwrap();
        assert_eq!(read(), cfg("WORLD"));

        // Already off: stays off.
        std::fs::write(config(&game), cfg("NOTHING")).unwrap();
        assert!(!before_join(&inst, &game).unwrap());
        restore(&inst, &game).unwrap();
        assert_eq!(read(), cfg("NOTHING"));
        std::fs::remove_dir_all(&inst).unwrap();
    }

    /// On a copy of a real config: PEAK_TEST_UT_CONFIG=<file> cargo test --lib -- --ignored real_config
    #[test]
    #[ignore]
    fn real_config() {
        let inst = std::env::temp_dir().join(format!("peak-joinfix-{}", uuid::Uuid::new_v4()));
        let game = inst.join("minecraft");
        std::fs::create_dir_all(game.join("config")).unwrap();
        let before = std::fs::read(std::env::var("PEAK_TEST_UT_CONFIG").unwrap()).unwrap();
        std::fs::write(config(&game), &before).unwrap();
        assert!(before_join(&inst, &game).unwrap());
        let off = std::fs::read_to_string(config(&game)).unwrap();
        let old = String::from_utf8(before.clone()).unwrap();
        for (a, b) in old.lines().zip(off.lines()).filter(|(a, b)| a != b) {
            println!("{a}  ->  {b}");
        }
        restore(&inst, &game).unwrap();
        assert_eq!(std::fs::read(config(&game)).unwrap(), before);
        std::fs::remove_dir_all(&inst).unwrap();
    }
}
