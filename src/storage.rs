//! Character files: one JSON file each, in one folder.
use crate::character::Character;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub zoom: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self { dark: true, zoom: 1.0 }
    }
}
impl Settings {
    /// Unreadable or missing settings fall back to the defaults.
    pub fn load(folder: &Path) -> Self {
        let mut s: Self = fs::read_to_string(folder.join("settings.cfg")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        s.zoom = s.zoom.clamp(0.6, 2.5);
        s
    }
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        write(&folder.join("settings.cfg"), &serde_json::to_string(self)?)
    }
}

/// What the library shows about a character file.
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub class: String,
    pub subclass: String,
    pub heritage: String,
    pub level: i32,
}

/// Lists the characters in the folder and the names of files that couldn't be read.
pub fn scan(folder: &Path) -> (Vec<Entry>, Vec<String>) {
    let (mut entries, mut unreadable) = (Vec::new(), Vec::new());
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        if path.extension().is_none_or(|e| e != "json") { continue; }
        match read(&path) {
            Ok(c) => entries.push(Entry {
                name: if c.name.is_empty() { "Unnamed".into() } else { c.name.clone() },
                heritage: c.heritage(), class: c.class, subclass: c.subclass, level: c.level, path,
            }),
            Err(_) => unreadable.push(file.file_name().to_string_lossy().into_owned()),
        }
    }
    entries.sort_by_key(|e| e.name.to_lowercase());
    (entries, unreadable)
}

pub fn read(path: &Path) -> Result<Character, String> {
    Character::from_json(&fs::read_to_string(path).map_err(|e| format!("The file could not be opened ({e})."))?)
}

/// Writes beside the target and swaps it in, so a crash or full disk never leaves half a character.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        io::Write::write_all(&mut f, text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() { let _ = fs::remove_file(&tmp); }
    result
}

/// A new file name for the character, readable and unique.
pub fn new_path(folder: &Path, c: &mut Character) -> PathBuf {
    c.id = format!("{:016x}", fastrand::u64(..));
    let slug: Vec<_> = c.name.split(|ch: char| !ch.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect();
    let mut slug = slug.join("-");
    slug.truncate(40);
    if slug.is_empty() { slug = "character".into(); }
    folder.join(format!("{slug}-{}.json", &c.id[..6]))
}
