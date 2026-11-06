//! `brandkit check <repo>`: the source guard. After `apply`, nothing a person could read may still
//! carry an upstream mark. In Rust that means string literals (comments and names stay, by rule 1
//! of the plan); in other files it means every line. Everything allowed is named in a `keep` rule
//! with its reason, and a `keep` rule that no longer matches anything is reported so the list
//! can't quietly outlive what it was written for.

use std::path::Path;

use crate::apply::{read_text, tracked_files};
use crate::lex;
use crate::manifest::{Keep, Kit, Tool};

#[derive(Debug)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub word: String,
    pub excerpt: String,
}

pub struct Outcome {
    pub findings: Vec<Finding>,
    pub unused_keeps: Vec<String>,
}

pub fn check(kit: &Kit, tool: &Tool) -> Result<Outcome, String> {
    let root = kit.worktree(&tool.name);
    let excluded = tool.globs(&tool.rules.exclude)?;
    let words = words(kit, tool);
    let keeps = compile_keeps(tool)?;
    let mut used = vec![false; keeps.len()];
    let mut findings = Vec::new();
    let forbids = tool.rules.forbid.iter().map(|f| Ok((tool.globs(&f.files)?, f))).collect::<Result<Vec<_>, String>>()?;
    for path in tracked_files(&root)?.iter().filter(|p| !excluded.is_match(p)).filter(|p| root.join(p).is_file()) {
        check_file(&root, path, &words, &keeps, &mut used, &mut findings)?;
        for (files, forbid) in forbids.iter().filter(|(files, _)| files.is_match(path)) {
            let _ = files;
            let Some(text) = read_text(&root.join(path)) else { continue };
            findings.extend(forbidden_lines(path, &text, forbid));
        }
    }
    let unused_keeps =
        tool.rules.keep.iter().zip(&used).filter(|(_, u)| !**u).map(|(k, _)| format!("{} / {}", k.path, k.contains.as_deref().unwrap_or("(whole file)"))).collect();
    Ok(Outcome { findings, unused_keeps })
}

fn forbidden_lines(path: &str, text: &str, forbid: &crate::manifest::Forbid) -> Vec<Finding> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| l.contains(forbid.contains.as_str()))
        .map(|(i, line)| Finding { path: path.to_string(), line: i + 1, word: format!("forbidden: {}", forbid.reason), excerpt: excerpt(line) })
        .collect()
}

/// What the guard looks for: the forbidden words in any case, the old name in its exact case.
#[derive(Debug)]
pub struct Words {
    any_case: Vec<String>,
    exact: Vec<String>,
    old_id: String,
    allowed: Vec<String>,
}

pub fn words(kit: &Kit, tool: &Tool) -> Words {
    let any_case = kit.brand.guard.words.iter().map(|w| w.to_lowercase()).collect();
    let exact = if tool.names.old_display.is_empty() { Vec::new() } else { vec![tool.names.old_display.clone()] };
    let allowed = ["credit", "copyright"].iter().map(|k| tool.value(k).to_string()).filter(|v| !v.is_empty()).collect();
    Words { any_case, exact, old_id: tool.names.old_id.clone(), allowed }
}

impl Words {
    /// The first forbidden word in `text`, ignoring the credit and copyright text.
    pub fn hit(&self, text: &str) -> Option<String> {
        let mut clean = text.to_string();
        for allowed in &self.allowed {
            clean = clean.replace(allowed, "");
        }
        let lower = clean.to_lowercase();
        if let Some(word) = self.any_case.iter().find(|w| lower.contains(w.as_str())) {
            return Some(word.clone());
        }
        self.exact.iter().find(|w| clean.contains(w.as_str())).cloned()
    }

    /// The first old-id hit a person would read: `gridcraft` standing alone or as a command name.
    /// `gridcraft_core`, `gridcraft.ui`, `gridcraft:open`, and `.gridcraft` as an extension are the
    /// internal names the plan keeps.
    pub fn id_hit(&self, text: &str) -> Option<String> {
        if self.old_id.is_empty() {
            return None;
        }
        let bytes = text.as_bytes();
        for (at, _) in text.match_indices(&self.old_id) {
            let before = at.checked_sub(1).map(|i| bytes[i]);
            let after = bytes.get(at + self.old_id.len()).copied();
            let word = |b: Option<u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'/' | b'\\'));
            let cli = text[at + self.old_id.len()..].starts_with("-cli");
            if !word(before) && (cli || (!word(after) && after != Some(b'-'))) {
                return Some(self.old_id.clone());
            }
        }
        None
    }
}

struct CompiledKeep {
    path: globset::GlobMatcher,
    contains: Option<String>,
}

fn compile_keeps(tool: &Tool) -> Result<Vec<CompiledKeep>, String> {
    tool.rules.keep.iter().map(|k: &Keep| {
        let glob = globset::Glob::new(&tool.fill(&k.path)).map_err(|e| format!("keep {}: {e}", k.path))?;
        Ok(CompiledKeep { path: glob.compile_matcher(), contains: k.contains.as_ref().map(|c| tool.fill(c)) })
    }).collect()
}

fn allowed(keeps: &[CompiledKeep], used: &mut [bool], path: &str, line: &str) -> bool {
    let mut any = false;
    for (keep, used) in keeps.iter().zip(used.iter_mut()) {
        if keep.path.is_match(path) && keep.contains.as_ref().is_none_or(|c| line.contains(c.as_str())) {
            *used = true;
            any = true;
        }
    }
    any
}

fn check_file(root: &Path, path: &str, words: &Words, keeps: &[CompiledKeep], used: &mut [bool], findings: &mut Vec<Finding>) -> Result<(), String> {
    let Some(text) = read_text(&root.join(path)) else { return Ok(()) };
    let mut report = |line_number: usize, line_text: &str, word: String, used: &mut [bool]| {
        if !allowed(keeps, used, path, line_text) {
            findings.push(Finding { path: path.to_string(), line: line_number, word, excerpt: excerpt(line_text) });
        }
    };
    if path.ends_with(".rs") {
        let literals = lex::string_literals(&text).map_err(|e| format!("{path}: {e}"))?;
        let lines: Vec<&str> = text.lines().collect();
        for range in literals {
            let literal = &text[range.clone()];
            let hit = words.hit(literal).or_else(|| words.id_hit(literal));
            if let Some(word) = hit {
                let number = lex::line_of(&text, range.start);
                let shown = lines.get(number.saturating_sub(1)).copied().unwrap_or(literal);
                report(number, shown, word, used);
            }
        }
    } else {
        for (i, line) in text.lines().enumerate() {
            if let Some(word) = words.hit(line) {
                report(i + 1, line, word, used);
            }
        }
    }
    Ok(())
}

fn excerpt(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.chars().count() <= 150 { trimmed.to_string() } else { trimmed.chars().take(150).chain("…".chars()).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exception in Grid's and Docs' audit config rests on this guard.
    #[test]
    fn the_zip_guard_stops_a_call_to_extract() {
        let kit = Kit::load().unwrap();
        for repo in ["gridcraft", "wordcraft"] {
            let tool = kit.tool(repo).unwrap();
            let guard = tool.rules.forbid.iter().find(|f| f.contains == ".extract(").expect(repo);
            assert!(tool.globs(&guard.files).unwrap().is_match("crates/docx/src/package.rs"), "{repo}");
            let found = forbidden_lines("crates/docx/src/package.rs", "let a = 1;\narchive.extract(dir)?;\n", guard);
            assert_eq!(found.iter().map(|f| f.line).collect::<Vec<_>>(), [2], "{repo}");
        }
    }

    fn words() -> Words {
        Words {
            any_case: vec!["artcraft".into(), "discord".into()],
            exact: vec!["GridCraft".into()],
            old_id: "gridcraft".into(),
            allowed: vec!["based on GridCraft by the ArtCraft team".into()],
        }
    }

    #[test]
    fn finds_marks_in_any_case_and_the_old_name_in_its_own_case() {
        let w = words();
        assert_eq!(w.hit("Join the DISCORD").as_deref(), Some("discord"));
        assert_eq!(w.hit("About GridCraft").as_deref(), Some("GridCraft"));
        assert_eq!(w.hit("gridcraft_core"), None);
    }

    #[test]
    fn the_credit_text_is_the_one_allowed_mention() {
        let w = words();
        assert_eq!(w.hit("Freehold Grid is based on GridCraft by the ArtCraft team. MIT"), None);
        assert_eq!(w.hit("Freehold Grid is based on GridCraft by the ArtCraft team, see GridCraft").as_deref(), Some("GridCraft"));
    }

    #[test]
    fn the_old_id_counts_only_where_a_person_reads_it() {
        let w = words();
        for reads in ["run gridcraft --control 1", "gridcraft-cli convert", "gridcraft"] {
            assert!(w.id_hit(reads).is_some(), "{reads}");
        }
        for internal in ["gridcraft_core", "gridcraft-engine", "gridcraft.ui", "gridcraft:open", "a/gridcraft.ico", "x.gridcraft"] {
            assert!(w.id_hit(internal).is_none(), "{internal}");
        }
    }
}
