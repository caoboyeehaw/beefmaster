//! UI sounds the user can swap: the app ships defaults (`apps/desktop/public/sounds/*.mp3`);
//! an MP3 with the same name dropped into `<home>/sounds/` replaces one. Names are a fixed
//! list, so a command argument never becomes a path of its own.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Value};
use ts_rs::TS;

use crate::research::{base64, open_with_os};
use crate::{arg, to_value, AppService};

/// Every sound the UI plays. Keep in step with `lib/sound.ts` and `scripts/kenney-sounds.py`.
pub const SOUND_NAMES: [&str; 9] = [
    "hover", "click", "tab", "toggle", "open", "close", "success", "error", "notify",
];
/// A custom file larger than this is ignored (UI sounds are a few KB).
pub const MAX_SOUND_BYTES: u64 = 1024 * 1024;

/// One named sound and whether a custom MP3 replaces the default.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SoundFile {
    /// `hover`, `click`, ...
    pub name: String,
    /// The file name to drop into the folder, e.g. `hover.mp3`.
    pub file: String,
    /// True when a usable custom file is in the folder.
    pub custom: bool,
    /// Full path of the custom file (whether or not it exists).
    pub path: String,
    /// Size of the file in the folder, if there is one.
    #[ts(type = "number | null")]
    pub bytes: Option<u64>,
    /// Why a file in the folder is not used (too big, not an MP3).
    pub problem: Option<String>,
}

/// The sounds folder and every named sound.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SoundsInfo {
    pub dir: String,
    pub sounds: Vec<SoundFile>,
    #[ts(type = "number")]
    pub max_bytes: u64,
}

pub(crate) fn dir(home: &Path) -> PathBuf {
    home.join("sounds")
}

fn check_name(name: &str) -> Result<&'static str, String> {
    SOUND_NAMES
        .iter()
        .find(|n| **n == name)
        .copied()
        .ok_or_else(|| format!("unknown sound `{name}`"))
}

/// MP3 with an ID3 tag, or starting on an MPEG audio frame sync.
fn looks_like_mp3(head: &[u8]) -> bool {
    head.starts_with(b"ID3") || (head.len() >= 2 && head[0] == 0xFF && head[1] & 0xE0 == 0xE0)
}

fn inspect(dir: &Path, name: &str) -> SoundFile {
    let path = dir.join(format!("{name}.mp3"));
    let meta = std::fs::metadata(&path).ok().filter(|m| m.is_file());
    let bytes = meta.map(|m| m.len());
    let problem = match bytes {
        None => None,
        Some(n) if n > MAX_SOUND_BYTES => Some(format!(
            "{n} bytes: larger than the {} KB limit",
            MAX_SOUND_BYTES / 1024
        )),
        Some(_) => {
            let mut head = [0u8; 3];
            let ok = std::fs::File::open(&path)
                .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
                .is_ok_and(|n| looks_like_mp3(&head[..n]));
            (!ok).then(|| "not an MP3 file".to_string())
        }
    };
    SoundFile {
        name: name.into(),
        file: format!("{name}.mp3"),
        custom: bytes.is_some() && problem.is_none(),
        path: path.to_string_lossy().into_owned(),
        bytes,
        problem,
    }
}

pub fn list(home: &Path) -> SoundsInfo {
    let d = dir(home);
    let _ = std::fs::create_dir_all(&d);
    SoundsInfo {
        dir: d.to_string_lossy().into_owned(),
        sounds: SOUND_NAMES.iter().map(|n| inspect(&d, n)).collect(),
        max_bytes: MAX_SOUND_BYTES,
    }
}

impl AppService {
    pub(crate) fn sounds_dispatch(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        let home = &self.home;
        match cmd {
            "sounds" => to_value(list(home)),
            // The custom file's bytes (base64), or null when the default plays.
            "sound_data" => {
                let name = check_name(&arg::<String>(a, "name")?)?;
                let s = inspect(&dir(home), name);
                if !s.custom {
                    return Ok(json!({ "name": name, "base64": null }));
                }
                let bytes = std::fs::read(&s.path).map_err(|e| format!("{}: {e}", s.file))?;
                Ok(json!({ "name": name, "base64": base64(&bytes) }))
            }
            // Back to the default: the custom file is renamed `<name>.mp3.bak`, not deleted.
            "sound_reset" => {
                let name = check_name(&arg::<String>(a, "name")?)?;
                let d = dir(home);
                let path = d.join(format!("{name}.mp3"));
                if path.is_file() {
                    std::fs::rename(&path, d.join(format!("{name}.mp3.bak")))
                        .map_err(|e| format!("reset {name}: {e}"))?;
                }
                to_value(list(home))
            }
            "sounds_open_folder" => {
                let d = dir(home);
                std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
                open_with_os(d.as_os_str())?;
                Ok(json!({ "path": d.to_string_lossy() }))
            }
            other => Err(format!("unknown command `{other}`")),
        }
    }
}
