//! Each agent's skill file: its own CLAUDE.md, compiled in from `crates/bm-agents/skills/`.
//! The file is handed to the agent at the start of every fresh session (trading crew) or every
//! turn (research crew, which is stateless), and shown on the agent's profile.

const SKILLS: [(&str, &str); 12] = [
    ("agent-1", include_str!("../skills/agent-1.md")),
    ("agent-2", include_str!("../skills/agent-2.md")),
    ("agent-3", include_str!("../skills/agent-3.md")),
    ("agent-4", include_str!("../skills/agent-4.md")),
    ("agent-5", include_str!("../skills/agent-5.md")),
    ("research-1", include_str!("../skills/research-1.md")),
    ("research-2", include_str!("../skills/research-2.md")),
    ("research-3", include_str!("../skills/research-3.md")),
    ("research-4", include_str!("../skills/research-4.md")),
    ("research-5", include_str!("../skills/research-5.md")),
    ("research-6", include_str!("../skills/research-6.md")),
    ("research-7", include_str!("../skills/research-7.md")),
];

/// The agent's skill file (markdown), empty for an unknown id.
pub fn skill(id: &str) -> &'static str {
    SKILLS
        .iter()
        .find(|(k, _)| *k == id)
        .map_or("", |(_, s)| s.trim())
}

/// The bullets under the skill file's `## Specialties` heading (the profile's tags).
pub fn specialties(id: &str) -> Vec<String> {
    skill(id)
        .lines()
        .skip_while(|l| l.trim() != "## Specialties")
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .filter_map(|l| l.trim().strip_prefix("- "))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Prompt preamble carrying the skill file.
pub(crate) fn preamble(id: &str) -> String {
    let s = skill(id);
    if s.is_empty() {
        String::new()
    } else {
        format!("== YOUR SKILL FILE (your CLAUDE.md) ==\n{s}\n== END SKILL FILE ==\n\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_agent_has_a_skill_with_specialties() {
        for (id, _) in SKILLS {
            assert!(skill(id).starts_with("# "), "{id}");
            let s = specialties(id);
            assert!((3..=6).contains(&s.len()), "{id}: {s:?}");
        }
        assert!(skill("nobody").is_empty());
        assert!(preamble("research-6").contains("Strike"));
    }
}
