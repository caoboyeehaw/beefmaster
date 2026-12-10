//! Model download: HTTPS from Hugging Face into `<models>/<id>/`. Each file streams into
//! `<name>.part` (an interrupted download resumes with an HTTP Range request), then its size
//! and SHA-256 are checked and only then is it renamed to its real name. A file with its real
//! name is therefore always a verified one.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::models::{ModelFile, ModelSpec};

const CHUNK: usize = 256 * 1024;

/// Told about progress: the file being fetched and the bytes of the whole model on disk.
pub type OnProgress<'a> = &'a mut dyn FnMut(&str, u64);

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("beefmaster/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// True when every file of the model is in `dir` with its final name and size.
pub fn is_complete(spec: &ModelSpec, dir: &Path) -> bool {
    spec.files.iter().all(|f| {
        std::fs::metadata(dir.join(f.name)).is_ok_and(|m| m.is_file() && m.len() == f.bytes)
    })
}

/// Bytes of the model on disk, finished files and `.part` files both.
pub fn bytes_on_disk(spec: &ModelSpec, dir: &Path) -> u64 {
    spec.files
        .iter()
        .map(|f| {
            let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            len(&dir.join(f.name)).max(len(&dir.join(part_name(f))))
        })
        .sum()
}

fn part_name(f: &ModelFile) -> String {
    format!("{}.part", f.name)
}

/// Fetches every missing file of `spec` into `dir`. `cancel` stops it between chunks and keeps
/// the `.part` file, so the next call resumes.
pub fn download(
    spec: &ModelSpec,
    dir: &Path,
    cancel: &AtomicBool,
    on_progress: OnProgress,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let agent = agent();
    let mut done_before = 0u64;
    for f in spec.files {
        let path = dir.join(f.name);
        if std::fs::metadata(&path).is_ok_and(|m| m.len() == f.bytes) {
            done_before += f.bytes;
            on_progress(f.name, done_before);
            continue;
        }
        fetch(&agent, spec, f, dir, cancel, &mut |n| {
            on_progress(f.name, done_before + n)
        })?;
        done_before += f.bytes;
    }
    Ok(())
}

fn fetch(
    agent: &ureq::Agent,
    spec: &ModelSpec,
    f: &ModelFile,
    dir: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), String> {
    let part = dir.join(part_name(f));
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > f.bytes {
        let _ = std::fs::remove_file(&part);
        have = 0;
    }
    let mut hasher = Sha256::new();
    if have > 0 {
        // Resuming: the bytes already on disk are part of the hash.
        let mut r = File::open(&part).map_err(|e| format!("{}: {e}", part.display()))?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            let n = r.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
    }
    if have < f.bytes {
        let url = spec.url(f);
        let mut req = agent.get(&url);
        if have > 0 {
            req = req.set("Range", &format!("bytes={have}-"));
        }
        let resp = req.call().map_err(|e| format!("{}: {e}", f.name))?;
        let append = match resp.status() {
            206 => true,
            200 => {
                // The server ignored the range: start over.
                hasher = Sha256::new();
                have = 0;
                false
            }
            s => return Err(format!("{}: HTTP {s}", f.name)),
        };
        if let Some(len) = resp
            .header("content-length")
            .and_then(|v| v.parse::<u64>().ok())
        {
            if have + len != f.bytes {
                return Err(format!(
                    "{}: the server offers {} bytes, expected {}; the upstream file changed",
                    f.name,
                    have + len,
                    f.bytes
                ));
            }
        }
        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&part)
            .map_err(|e| format!("{}: {e}", part.display()))?;
        let mut body = resp.into_reader();
        let mut buf = vec![0u8; CHUNK];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            let n = body
                .read(&mut buf)
                .map_err(|e| format!("{}: {e} (download again to resume)", f.name))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .map_err(|e| format!("{}: {e}", part.display()))?;
            hasher.update(&buf[..n]);
            have += n as u64;
            if have > f.bytes {
                break;
            }
            progress(have);
        }
        out.flush().map_err(|e| e.to_string())?;
    }
    let sum = hex(&hasher.finalize());
    if have != f.bytes || sum != f.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(format!(
            "{}: verification failed ({have} of {} bytes, sha256 {}); the partial file was removed, download again",
            f.name,
            f.bytes,
            &sum[..12]
        ));
    }
    std::fs::rename(&part, dir.join(f.name)).map_err(|e| format!("{}: {e}", f.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_lowercase_pairs() {
        assert_eq!(hex(&[0x00, 0xab, 0x0f]), "00ab0f");
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn completeness_needs_every_file_at_full_size() {
        let dir = std::env::temp_dir().join(format!("bm-speech-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let spec = &crate::models::MODELS[0];
        assert!(!is_complete(spec, &dir));
        std::fs::write(dir.join("config.json.part"), b"{}").unwrap();
        assert_eq!(bytes_on_disk(spec, &dir), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
