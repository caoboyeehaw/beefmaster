//! The Research dump: every research report, kept in the app instead of as GitHub issues.
//!
//! Reports live in `docs/research-dump/`: `index.json` lists them in reading order (a
//! `bm_core::ResearchDumpEntry` each), each report is one markdown file, and every chart it
//! embeds is a copy under `img/<hash>.svg`, so nothing loads from the network. `build.rs`
//! compiles the folder into this crate; the app shows it in the Lab tab's Research dump view.
//!
//! `bm-lab dump add` files a new report: it copies the body, copies each chart the body embeds
//! (a path into this repo, or a raw.githubusercontent.com link to one) into `img/` under its
//! content hash, rewrites the links, and appends the entry to the index.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use bm_core::{ResearchDumpDoc, ResearchDumpEntry, ResearchDumpImage};

mod files {
    include!(concat!(env!("OUT_DIR"), "/research_dump.rs"));
}

/// Where the dump lives, from the repository root.
pub const DIR: &str = "docs/research-dump";

fn file(name: &str) -> Option<&'static str> {
    files::FILES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
}

/// Every report, in reading order (oldest round first). Empty if the index is missing.
pub fn entries() -> Vec<ResearchDumpEntry> {
    file("index.json")
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or_default()
}

/// Image paths a markdown body embeds, in order of first use: `![alt](path)` targets.
pub fn image_refs(markdown: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = markdown;
    while let Some(i) = rest.find("![") {
        rest = &rest[i + 2..];
        let Some(close) = rest.find("](") else { break };
        let after = &rest[close + 2..];
        let Some(end) = after.find(')') else { break };
        let target = after[..end].trim().to_owned();
        if !out.contains(&target) {
            out.push(target);
        }
        rest = &after[end..];
    }
    out
}

/// Link targets a markdown body points to: `[text](url)` targets, images (`![..](..)`) left
/// out, in order of first use.
pub fn link_refs(markdown: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = markdown;
    while let Some(i) = rest.find("](") {
        let image = rest[..i]
            .rfind('[')
            .is_some_and(|o| o > 0 && rest.as_bytes()[o - 1] == b'!');
        let after = &rest[i + 2..];
        let Some(end) = after.find(')') else { break };
        let target = after[..end].trim().to_owned();
        if !image && !target.is_empty() && !out.contains(&target) {
            out.push(target);
        }
        rest = &after[end..];
    }
    out
}

/// Whether a compiled-in report links to `url` (an `https://` link, exactly as written): the
/// only report links the app opens in the system browser.
pub fn cites(url: &str) -> bool {
    url.starts_with("https://")
        && !url.chars().any(char::is_whitespace)
        && entries()
            .iter()
            .filter_map(|e| file(&e.file))
            .any(|md| link_refs(md).iter().any(|l| l == url))
}

/// One report with its markdown and the charts it embeds.
pub fn doc(id: &str) -> Option<ResearchDumpDoc> {
    let entry = entries().into_iter().find(|e| e.id == id)?;
    let markdown = file(&entry.file)?.to_owned();
    let images = image_refs(&markdown)
        .into_iter()
        .filter_map(|p| {
            file(&p).map(|svg| ResearchDumpImage {
                path: p,
                svg: svg.to_owned(),
            })
        })
        .collect();
    Some(ResearchDumpDoc {
        entry,
        markdown,
        images,
    })
}

/// Problems with the compiled-in dump: entries without a file, duplicate ids, charts that
/// are missing or not local, and files no entry uses. Empty = sound.
pub fn problems() -> Vec<String> {
    let mut out = Vec::new();
    let list = entries();
    if list.is_empty() {
        out.push("index.json is missing or empty".into());
    }
    let mut used: Vec<String> = vec![
        "index.json".into(),
        "README.md".into(),
        "TEMPLATE.md".into(),
    ];
    for (i, e) in list.iter().enumerate() {
        if list[..i].iter().any(|o| o.id == e.id) {
            out.push(format!("duplicate id {}", e.id));
        }
        let Some(md) = file(&e.file) else {
            out.push(format!("{}: no file {}", e.id, e.file));
            continue;
        };
        used.push(e.file.clone());
        for r in image_refs(md) {
            if !r.starts_with("img/") {
                out.push(format!("{}: chart is not a local copy: {r}", e.id));
            } else if file(&r).is_none() {
                out.push(format!("{}: missing chart {r}", e.id));
            } else {
                used.push(r);
            }
        }
    }
    for (name, _) in files::FILES {
        if !used.iter().any(|u| u == name) {
            out.push(format!("{name} is not used by any entry"));
        }
    }
    out
}

// ------------------------------------------------------------------ dump add

/// 64-bit FNV-1a, hex: a stable content name for a chart copy (no hashing dependency).
fn content_hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The repository-relative path an image link points at: `docs/...` inside a raw GitHub
/// link to this repo (query dropped), or a plain relative path. `None` for anything else.
pub fn local_path(link: &str) -> Option<String> {
    let link = link.split(['?', '#']).next()?.trim();
    let rel = if let Some(rest) = link.strip_prefix("https://raw.githubusercontent.com/") {
        let i = rest.find("/docs/")?;
        &rest[i + 1..]
    } else if link.contains("://") || link.starts_with('/') {
        return None;
    } else {
        link.trim_start_matches("./")
    };
    let ok = rel.ends_with(".svg") && !rel.split('/').any(|p| p == ".." || p.is_empty());
    ok.then(|| rel.to_owned())
}

struct AddOpts {
    root: PathBuf,
    body: PathBuf,
    entry: ResearchDumpEntry,
}

const ADD_USAGE: &str = "usage: bm-lab dump add --id round-27 --title \"Round 27, <topic>\" --rounds 27 --body <file.md> [--date YYYY-MM-DD] [--root .]
  Files a research report in docs/research-dump: copies the body, copies every chart it embeds
  (a path relative to the body or the repo, like report/equity.svg in docs/lab/REPORT.md, or a
  raw.githubusercontent.com link to one) into img/<hash>.svg, rewrites the links, and appends
  the entry to index.json. Usual use: --body docs/lab/REPORT.md after `bm-lab report`.
       bm-lab dump check  (lists problems with the compiled-in dump; none = sound)";

fn parse_add(args: &[String]) -> Result<AddOpts, String> {
    let mut o = AddOpts {
        root: PathBuf::from("."),
        body: PathBuf::new(),
        entry: ResearchDumpEntry {
            source: "research dump".into(),
            date: crate::report::ymd(bm_data::now()),
            ..Default::default()
        },
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "--id" => o.entry.id = val()?,
            "--title" => o.entry.title = val()?,
            "--rounds" => o.entry.rounds = val()?,
            "--date" => o.entry.date = val()?,
            "--body" => o.body = PathBuf::from(val()?),
            "--root" => o.root = PathBuf::from(val()?),
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let id_ok = !o.entry.id.is_empty()
        && o.entry
            .id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !id_ok {
        return Err("--id must be lower-case letters, digits and '-', e.g. round-27".into());
    }
    if o.entry.title.trim().is_empty() || o.entry.rounds.trim().is_empty() {
        return Err("--title and --rounds are required".into());
    }
    if o.body.as_os_str().is_empty() {
        return Err("--body is required".into());
    }
    o.entry.file = format!("{}.md", o.entry.id);
    Ok(o)
}

/// File `body` under `entry` in the dump at `root/docs/research-dump`. A relative chart link
/// is read from `body_dir` (the body file's folder) when it is there, else from `root`, so
/// `docs/lab/REPORT.md`'s `report/equity.svg` links work as they are. Returns the charts
/// copied. Refuses an id that is already in the index.
pub fn add(
    root: &Path,
    body_dir: &Path,
    entry: &ResearchDumpEntry,
    body: &str,
) -> Result<Vec<String>, String> {
    let dir = root.join(DIR);
    let index_path = dir.join("index.json");
    let mut index: Vec<ResearchDumpEntry> = match std::fs::read_to_string(&index_path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("index.json: {e}"))?,
        Err(_) => Vec::new(),
    };
    if index.iter().any(|e| e.id == entry.id) {
        return Err(format!("{} is already in the research dump", entry.id));
    }
    std::fs::create_dir_all(dir.join("img")).map_err(|e| e.to_string())?;
    let mut text = body.replace("\r\n", "\n");
    let mut copied = Vec::new();
    for link in image_refs(body) {
        if link.starts_with("img/") {
            continue;
        }
        let rel = local_path(&link)
            .ok_or_else(|| format!("chart link is not a file in this repo: {link}"))?;
        let near = body_dir.join(&rel);
        let path = if !link.contains("://") && near.is_file() {
            near
        } else {
            root.join(&rel)
        };
        let bytes = std::fs::read(&path).map_err(|e| format!("read chart {rel}: {e}"))?;
        let name = format!("img/{}.svg", content_hash(&bytes));
        std::fs::write(dir.join(&name), &bytes).map_err(|e| e.to_string())?;
        text = text.replace(&format!("]({link})"), &format!("]({name})"));
        copied.push(name);
    }
    std::fs::write(dir.join(&entry.file), text).map_err(|e| e.to_string())?;
    index.push(entry.clone());
    let mut json = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    json.push('\n');
    std::fs::write(&index_path, json).map_err(|e| e.to_string())?;
    Ok(copied)
}

pub fn main(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("add") => {
            let o = match parse_add(&args[1..]) {
                Err(e) if e.is_empty() => {
                    println!("{ADD_USAGE}");
                    return Ok(());
                }
                other => other?,
            };
            let body = std::fs::read_to_string(&o.body)
                .map_err(|e| format!("read {}: {e}", o.body.display()))?;
            let dir = o.body.parent().unwrap_or(Path::new("."));
            let copied = add(&o.root, dir, &o.entry, &body)?;
            eprintln!(
                "filed {} with {} charts in {DIR}; rebuild the app to see it",
                o.entry.id,
                copied.len()
            );
            Ok(())
        }
        Some("check") => {
            let p = problems();
            let mut out = String::new();
            for x in &p {
                let _ = writeln!(out, "  {x}");
            }
            if p.is_empty() {
                println!("research dump: {} reports, no problems", entries().len());
                Ok(())
            } else {
                Err(format!("research dump problems:\n{out}"))
            }
        }
        _ => {
            println!("{ADD_USAGE}");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_dump_is_sound() {
        assert_eq!(problems(), Vec::<String>::new());
        let list = entries();
        assert!(list.len() >= 17, "{}", list.len());
        assert_eq!(list[0].id, "round-01-11");
        let d = doc("round-22").expect("round 22");
        assert!(d.markdown.contains("## "), "full text");
        assert!(!d.images.is_empty());
        assert!(d
            .images
            .iter()
            .all(|i| i.svg.trim_start().starts_with("<svg")));
        assert!(doc("nope").is_none());
    }

    #[test]
    fn finds_image_refs() {
        let md = "a ![x](img/a.svg) b ![y](img/b.svg) ![x](img/a.svg) [link](http://e) ![bad";
        assert_eq!(image_refs(md), vec!["img/a.svg", "img/b.svg"]);
    }

    #[test]
    fn finds_link_refs_and_cited_links() {
        let md =
            "a ![x](img/a.svg) [one](https://e.com/a) [two](round-12.md) [one](https://e.com/a)";
        assert_eq!(link_refs(md), vec!["https://e.com/a", "round-12.md"]);
        // The footer link every report carries opens; nothing else does.
        assert!(cites("https://claude.ai/code"));
        for no in [
            "https://claude.ai/code/other",
            "http://claude.ai/code",
            "https://example.com/",
            "img/a.svg",
            "",
        ] {
            assert!(!cites(no), "{no}");
        }
    }

    #[test]
    fn local_paths() {
        assert_eq!(
            local_path(
                "https://raw.githubusercontent.com/o/r/abc123/docs/lab/report/eq.svg?sanitize=true"
            )
            .as_deref(),
            Some("docs/lab/report/eq.svg")
        );
        assert_eq!(
            local_path("docs/lab/report/eq.svg").as_deref(),
            Some("docs/lab/report/eq.svg")
        );
        for bad in [
            "https://example.com/docs/a.svg",
            "/etc/a.svg",
            "docs/../../a.svg",
            "docs/a.png",
        ] {
            assert!(local_path(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn add_copies_charts_and_appends() {
        let root = std::env::temp_dir().join(format!("bm-dump-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/lab/report")).unwrap();
        std::fs::write(root.join("docs/lab/report/eq.svg"), "<svg>1</svg>").unwrap();
        let entry = ResearchDumpEntry {
            id: "round-27".into(),
            title: "Round 27, test".into(),
            rounds: "27".into(),
            date: "2026-12-16".into(),
            source: "research dump".into(),
            url: String::new(),
            file: "round-27.md".into(),
        };
        let body = "## Summary\n![Equity](https://raw.githubusercontent.com/o/r/sha/docs/lab/report/eq.svg?sanitize=true)\n";
        let copied = add(&root, &root, &entry, body).unwrap();
        assert_eq!(copied.len(), 1);
        let dir = root.join(DIR);
        let md = std::fs::read_to_string(dir.join("round-27.md")).unwrap();
        assert!(md.contains(&format!("]({})", copied[0])), "{md}");
        assert_eq!(
            std::fs::read_to_string(dir.join(&copied[0])).unwrap(),
            "<svg>1</svg>"
        );
        let idx: Vec<ResearchDumpEntry> =
            serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).unwrap())
                .unwrap();
        assert_eq!(idx, vec![entry.clone()]);
        assert!(add(&root, &root, &entry, body).is_err(), "same id twice");
        let mut e2 = entry.clone();
        e2.id = "round-28".into();
        e2.file = "round-28.md".into();
        assert!(add(&root, &root, &e2, "![x](https://example.com/a.svg)").is_err());
        // A link relative to the body's folder, as docs/lab/REPORT.md writes them.
        let mut e3 = entry.clone();
        e3.id = "round-29".into();
        e3.file = "round-29.md".into();
        let near = add(&root, &root.join("docs/lab"), &e3, "![e](report/eq.svg)").unwrap();
        assert_eq!(near, copied, "same chart, same content name");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn add_args() {
        let a = |s: &str| -> Vec<String> { s.split_whitespace().map(String::from).collect() };
        let o = parse_add(&a("--id round-27 --title T --rounds 27 --body b.md")).unwrap();
        assert_eq!(o.entry.file, "round-27.md");
        assert_eq!(o.entry.source, "research dump");
        assert!(parse_add(&a("--id Round_27 --title T --rounds 27 --body b.md")).is_err());
        assert!(parse_add(&a("--id round-27 --rounds 27 --body b.md")).is_err());
        assert_eq!(parse_add(&a("--help")).err().as_deref(), Some(""));
    }
}
