//! Compiles `docs/research-dump` (index, reports and their charts) into `bm-lab`, so the app's
//! Research dump works from an installed build with no repository on disk.

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let dir = manifest.join("../../docs/research-dump");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for (prefix, d) in [("", dir.clone()), ("img/", dir.join("img"))] {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let ext = p.extension().and_then(|x| x.to_str()).unwrap_or_default();
            if p.is_file() && matches!(ext, "md" | "json" | "svg") {
                files.push((format!("{prefix}{name}"), p));
            }
        }
    }
    files.sort();
    let mut out = String::from(
        "/// Every file of `docs/research-dump`: (path inside it, text).\npub const FILES: &[(&str, &str)] = &[\n",
    );
    for (name, path) in &files {
        let abs = path.canonicalize().unwrap_or_else(|_| path.clone());
        let _ = writeln!(
            out,
            "    ({name:?}, include_str!({:?})),",
            abs.display().to_string()
        );
    }
    out.push_str("];\n");
    let dest = PathBuf::from(std::env::var("OUT_DIR").expect("out dir")).join("research_dump.rs");
    std::fs::write(dest, out).expect("write research_dump.rs");
}
