//! Named backups: one self-contained TOML file each, holding the mixer and the
//! frontend's display preferences. Files can be copied between machines.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::persist::{atomic_write, config_dir, Profile};

const FORMAT: u32 = 1;

/// What the mixer looked like just before the latest restore. Restoring this
/// one undoes that restore.
pub const UNDO: &str = "Before last restore";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    format: u32,
    /// Opaque to us: the frontend's own keys and values.
    #[serde(default)]
    pub ui: BTreeMap<String, String>,
    pub mixer: Profile,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    /// File time, ms since the epoch.
    pub saved_ms: u64,
}

pub fn dir() -> PathBuf {
    config_dir().join("backups")
}

/// Names become file names, so they must not be able to leave the folder.
fn path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let ok = !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 60
        && !name.starts_with('.')
        && !name.chars().any(|c| c == '/' || c == '\\' || c.is_control());
    if !ok {
        return Err("Use a name of up to 60 characters, without slashes or a leading dot.".into());
    }
    Ok(dir.join(format!("{name}.toml")))
}

pub fn save(dir: &Path, name: &str, mixer: Profile, ui: BTreeMap<String, String>) -> Result<(), String> {
    let path = path(dir, name)?;
    if name != UNDO && path.exists() {
        return Err(format!("There is already a backup called “{name}”."));
    }
    let text = toml::to_string_pretty(&Backup { format: FORMAT, ui, mixer }).map_err(|e| e.to_string())?;
    atomic_write(&path, &text).map_err(|e| format!("Could not save the backup: {e}"))
}

pub fn load(dir: &Path, name: &str) -> Result<Backup, String> {
    let text = fs::read_to_string(path(dir, name)?).map_err(|e| format!("Could not read the backup: {e}"))?;
    parse(&text, name)
}

fn parse(text: &str, name: &str) -> Result<Backup, String> {
    let mut b: Backup = toml::from_str(text).map_err(|e| {
        tracing::warn!("backup {name}: {e}");
        "That file is damaged or is not a linuxmeeter backup.".to_string()
    })?;
    if b.format > FORMAT {
        return Err("That backup was made by a newer version of linuxmeeter.".into());
    }
    b.mixer.normalize();
    Ok(b)
}

/// Copies a backup file picked from anywhere into the folder, so it shows in
/// the list and can be restored like any other. `file_name` is the picked
/// file's name; the backup is named after it, made unique. Returns that name.
pub fn import(dir: &Path, file_name: &str, text: &str) -> Result<String, String> {
    parse(text, file_name)?;
    let base = name_from_file(file_name);
    let name = (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base} ({n})") })
        .find(|n| !path(dir, n).map(|p| p.exists()).unwrap_or(true))
        .expect("an unused name");
    atomic_write(&path(dir, &name)?, text).map_err(|e| format!("Could not copy the backup: {e}"))?;
    Ok(name)
}

/// A valid backup name from any file name: no extension, no slashes or
/// control characters, no leading dot, short enough to take a " (n)" suffix.
fn name_from_file(file_name: &str) -> String {
    let stem = file_name.strip_suffix(".toml").unwrap_or(file_name);
    let clean: String = stem
        .chars()
        .map(|c| if c == '/' || c == '\\' || c.is_control() { '_' } else { c })
        .take(54)
        .collect();
    let clean = clean.trim().trim_start_matches('.').trim().to_string();
    // The undo copy is overwritten by every restore; an import must not be.
    if clean.is_empty() || clean == UNDO { "Imported".into() } else { clean }
}

pub fn delete(dir: &Path, name: &str) -> Result<(), String> {
    fs::remove_file(path(dir, name)?).map_err(|e| format!("Could not delete the backup: {e}"))
}

/// Newest first.
pub fn list(dir: &Path) -> Vec<BackupInfo> {
    let mut out: Vec<BackupInfo> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.path();
            let name = file.file_stem()?.to_str()?.to_string();
            if file.extension()? != "toml" || path(dir, &name).is_err() {
                return None;
            }
            let saved = entry.metadata().ok()?.modified().ok()?;
            Some(BackupInfo { name, saved_ms: saved.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64 })
        })
        .collect();
    out.sort_by(|a, b| b.saved_ms.cmp(&a.saved_ms).then_with(|| a.name.cmp(&b.name)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new(tag: &str) -> Self {
            let d = std::env::temp_dir().join(format!("lm-backup-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            Temp(d)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mixer() -> Profile {
        let mut p = Profile { take_default_output: true, strips: vec![], buses: vec![] };
        p.normalize();
        p
    }

    #[test]
    fn round_trips_the_mixer_and_the_ui() {
        let t = Temp::new("roundtrip");
        let mut m = mixer();
        m.strips[0].gain_db = f32::NEG_INFINITY; // a fader pulled all the way down
        m.buses[0].eq.enabled = true;
        m.buses[0].eq.bands[1].gain_db = -4.5;
        let ui = BTreeMap::from([("lm.theme".to_string(), r##"{"accent":"#049a00"}"##.to_string())]);
        save(&t.0, "Stream night 7.12", m.clone(), ui.clone()).unwrap();

        assert_eq!(list(&t.0).iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Stream night 7.12"]);
        let back = load(&t.0, "Stream night 7.12").unwrap();
        assert_eq!(back.ui, ui);
        assert!(back.mixer.take_default_output);
        assert_eq!(back.mixer.strips, m.strips);
        assert_eq!(back.mixer.buses, m.buses);

        delete(&t.0, "Stream night 7.12").unwrap();
        assert!(list(&t.0).is_empty());
    }

    #[test]
    fn never_overwrites_a_backup_except_the_undo_copy() {
        let t = Temp::new("overwrite");
        save(&t.0, "A", mixer(), BTreeMap::new()).unwrap();
        assert!(save(&t.0, "A", mixer(), BTreeMap::new()).is_err());
        save(&t.0, UNDO, mixer(), BTreeMap::new()).unwrap();
        save(&t.0, UNDO, mixer(), BTreeMap::new()).unwrap();
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        let t = Temp::new("names");
        for bad in ["", " ", "..", "../x", "a/b", "a\\b", ".hidden", "x\n", " x", &"x".repeat(61)] {
            assert!(path(&t.0, bad).is_err(), "{bad:?}");
        }
        assert!(path(&t.0, "Días & noches (2)").is_ok());
    }

    #[test]
    fn imports_a_picked_file_under_a_free_name() {
        let t = Temp::new("import");
        save(&t.0, "Stream", mixer(), BTreeMap::new()).unwrap();
        let text = fs::read_to_string(t.0.join("Stream.toml")).unwrap();

        assert_eq!(import(&t.0, "Stream.toml", &text).unwrap(), "Stream (2)");
        assert_eq!(import(&t.0, "Stream.toml", &text).unwrap(), "Stream (3)");
        assert_eq!(import(&t.0, "../.evil/x.toml", &text).unwrap(), "_.evil_x");
        assert_eq!(import(&t.0, ".toml", &text).unwrap(), "Imported");
        assert_eq!(import(&t.0, &format!("{UNDO}.toml"), &text).unwrap(), "Imported (2)");
        assert_eq!(import(&t.0, &format!("{}.toml", "y".repeat(80)), &text).unwrap(), "y".repeat(54));
        assert!(load(&t.0, "Stream (2)").is_ok());
        assert_eq!(list(&t.0).len(), 7);

        assert!(import(&t.0, "notes.toml", "hello").unwrap_err().contains("damaged"));
        assert!(!t.0.join("notes.toml").exists(), "a bad file is not copied");
    }

    #[test]
    fn rejects_files_it_cannot_restore() {
        let t = Temp::new("bad");
        assert!(list(&t.0).is_empty(), "no folder yet is simply no backups");
        assert!(load(&t.0, "missing").is_err());
        fs::create_dir_all(&t.0).unwrap();
        fs::write(t.0.join("junk.toml"), "hello").unwrap();
        assert!(load(&t.0, "junk").unwrap_err().contains("damaged"));
        fs::write(t.0.join("future.toml"), "format = 99\n[mixer]\nstrips = []\nbuses = []\n").unwrap();
        assert!(load(&t.0, "future").unwrap_err().contains("newer"));
    }
}
