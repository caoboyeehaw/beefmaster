//! Append-only blackboard: one JSON `BlackboardPost` per line in `blackboard.jsonl`.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use bm_core::BlackboardPost;

pub struct Blackboard {
    path: PathBuf,
    posts: Vec<BlackboardPost>,
    next_id: i64,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Blackboard {
    /// Load existing posts (bad lines are skipped).
    pub fn open(path: PathBuf) -> Self {
        let posts: Vec<BlackboardPost> = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        let next_id = posts.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        Self {
            path,
            posts,
            next_id,
        }
    }

    pub fn append(
        &mut self,
        author: &str,
        kind: &str,
        text: &str,
        data: serde_json::Value,
    ) -> BlackboardPost {
        let post = BlackboardPost {
            id: self.next_id,
            at_ms: now_ms(),
            author: author.into(),
            kind: kind.into(),
            text: text.into(),
            data,
        };
        self.next_id += 1;
        if let Ok(line) = serde_json::to_string(&post) {
            if let Some(dir) = self.path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
            {
                let _ = writeln!(f, "{line}");
            }
        }
        self.posts.push(post.clone());
        post
    }

    /// Last `limit` posts, oldest first.
    pub fn recent(&self, limit: usize) -> Vec<BlackboardPost> {
        let n = self.posts.len();
        self.posts[n.saturating_sub(limit)..].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_persist_reload() {
        let dir = std::env::temp_dir().join(format!("bm-bb-{}", std::process::id()));
        let path = dir.join("bb.jsonl");
        let _ = std::fs::remove_dir_all(&dir);
        let mut b = Blackboard::open(path.clone());
        b.append("agent-1", "idea", "one", serde_json::Value::Null);
        b.append("agent-2", "note", "two", serde_json::json!({"k":1}));
        let b2 = Blackboard::open(path);
        assert_eq!(b2.recent(10).len(), 2);
        assert_eq!(b2.recent(1)[0].text, "two");
        assert_eq!(b2.next_id, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
