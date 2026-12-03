//! `brandkit apply <repo>`: turns a clean base into the branded tree. It refuses a dirty tree: the
//! credit text names the old tool, so applying over an applied tree would rewrite the credit. A rule
//! that matched nothing is reported, because that usually means upstream moved the text it was
//! written for.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;

use crate::lex;
use crate::manifest::{Kit, Mode, Replace, Tool};

#[derive(Debug, Default)]
pub struct Report {
    pub removed: usize,
    pub lines_dropped: usize,
    pub replacements: usize,
    pub files_changed: usize,
    pub stale: Vec<String>,
}

/// The tree in memory: each file is read once and written once at the end, because E: is slow and a
/// rule list times the file count is a lot of reads.
struct Tree<'a> {
    root: &'a Path,
    /// `None`: not text (an image, a font), or missing.
    texts: HashMap<String, Option<String>>,
    dirty: BTreeSet<String>,
}

impl<'a> Tree<'a> {
    fn new(root: &'a Path) -> Self {
        Self { root, texts: HashMap::new(), dirty: BTreeSet::new() }
    }

    fn get(&mut self, path: &str) -> Option<&str> {
        let root = self.root;
        self.texts.entry(path.to_string()).or_insert_with(|| read_text(&root.join(path))).as_deref()
    }

    fn set(&mut self, path: &str, text: String) {
        self.texts.insert(path.to_string(), Some(text));
        self.dirty.insert(path.to_string());
    }

    fn flush(&self) -> Result<usize, String> {
        for path in &self.dirty {
            if let Some(Some(text)) = self.texts.get(path) {
                write_text(&self.root.join(path), text)?;
            }
        }
        Ok(self.dirty.len())
    }
}

pub fn apply(kit: &Kit, tool: &Tool) -> Result<Report, String> {
    let root = kit.worktree(&tool.name);
    if !git(&root, &["status", "--porcelain"])?.trim().is_empty() {
        return Err(format!("{} has uncommitted changes; apply needs a clean tree", root.display()));
    }
    let mut report = Report::default();
    let excluded = tool.globs(&tool.rules.exclude)?;

    // Removals first, so nothing below edits a file about to go.
    let removals = tool.globs(&tool.rules.remove_paths)?;
    let mut files = Vec::new();
    for path in tracked_files(&root)? {
        if removals.is_match(&path) {
            std::fs::remove_file(root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
            remove_empty_parents(&root, &path);
            report.removed += 1;
        } else if !excluded.is_match(&path) {
            files.push(path);
        }
    }

    let mut tree = Tree::new(&root);
    for line in text_rules(tool, &mut tree, &files, &mut report)? {
        if let Some(path) = line.unreached_named.first() {
            return Err(format!("{path}: \"{}\" is here but not inside a string; a rule that changes code needs mode = \"text\"", line.text));
        }
    }

    for rule in &tool.rules.write {
        let path = kit.home.join("templates").join(&rule.template);
        let template = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        tree.set(&tool.fill(&rule.path), tool.fill(&template));
    }

    for rule in &tool.rules.append {
        let path = tool.fill(&rule.path);
        let text = tree.get(&path).ok_or_else(|| format!("{path}: can't read"))?;
        let joined = format!("{text}
{}", tool.fill(&rule.text));
        tree.set(&path, joined);
    }

    report.files_changed = tree.flush()?;

    for rule in &tool.rules.copy {
        let from = kit.home.join(tool.fill(&rule.from).replace("{tool}", &tool.name));
        if !from.is_dir() {
            return Err(format!("copy: {} is not a folder", from.display()));
        }
        let to = root.join(tool.fill(&rule.to));
        report.files_changed += copy_dir(&from, &to)?;
    }
    Ok(report)
}

/// Every file under `from` to the same place under `to`, overwriting; returns how many.
fn copy_dir(from: &Path, to: &Path) -> Result<usize, String> {
    let mut n = 0;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            n += copy_dir(&src, &dst)?;
        } else {
            std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
            std::fs::copy(&src, &dst).map_err(|e| format!("{} -> {}: {e}", src.display(), dst.display()))?;
            n += 1;
        }
    }
    Ok(n)
}

/// What one rule did. Separate from `Report` because `brandkit rules` shows every rule, not a total.
#[derive(Debug, Default)]
pub struct RuleLine {
    pub kind: &'static str,
    pub text: String,
    pub hits: usize,
    /// Exactly named files where the text is present and the rule, in literal mode, can't reach it.
    pub unreached_named: Vec<String>,
    /// The same in files a broad pattern took in; usually a name in a comment or an identifier.
    pub unreached_broad: Vec<String>,
    /// Exactly named files where the rule changed nothing.
    pub named_untouched: Vec<String>,
    /// Exactly named files that still hold the text on a code line after the rule ran.
    pub left_in_code: Vec<String>,
}

fn text_rules(tool: &Tool, tree: &mut Tree<'_>, files: &[String], report: &mut Report) -> Result<Vec<RuleLine>, String> {
    let mut lines = Vec::new();

    for rule in &tool.rules.drop_lines {
        let set = tool.globs(&rule.files)?;
        let needle = tool.fill(&rule.contains);
        let mut hits = 0;
        for path in files.iter().filter(|p| set.is_match(p)) {
            let Some(text) = tree.get(path) else { continue };
            if !text.contains(&needle) {
                continue;
            }
            let kept: String = text.split_inclusive('\n').filter(|line| !line.contains(&needle)).collect();
            hits += text.split_inclusive('\n').count() - kept.split_inclusive('\n').count();
            tree.set(path, kept);
        }
        report.lines_dropped += hits;
        if hits == 0 {
            report.stale.push(format!("drop_lines: {needle}"));
        }
        lines.push(RuleLine { kind: "drop_lines", text: needle, hits, ..RuleLine::default() });
    }

    for rule in &tool.rules.replace {
        let line = replace_rule(tool, rule, tree, files)?;
        report.replacements += line.hits;
        if line.hits == 0 {
            report.stale.push(format!("replace: {}", line.text));
        }
        lines.push(line);
    }

    for rule in &tool.rules.toml_set {
        let path = tool.fill(&rule.file);
        let text = tree.get(&path).ok_or_else(|| format!("{path}: can't read"))?;
        let new = set_toml(text, &rule.path, &tool.fill(&rule.value)).map_err(|e| format!("{path}: {e}"))?;
        tree.set(&path, new);
    }

    for rule in &tool.rules.toml_drop {
        let path = tool.fill(&rule.file);
        // A common rule: not every repo has this file.
        let Some(text) = tree.get(&path) else { continue };
        let (new, dropped) = drop_tables(text, &rule.array, &rule.key, &rule.prefix).map_err(|e| format!("{path}: {e}"))?;
        tree.set(&path, new);
        report.lines_dropped += dropped;
        if dropped == 0 {
            report.stale.push(format!("toml_drop: {} {}", rule.array, rule.prefix));
        }
        lines.push(RuleLine { kind: "toml_drop", text: format!("{} {}", rule.array, rule.prefix), hits: dropped, ..RuleLine::default() });
    }

    Ok(lines)
}

/// `brandkit rules`: the text rules over `tree`, a plain copy of the base, with nothing written back.
pub fn audit_rules(kit: &Kit, tool: &Tool, tree_root: &Path) -> Result<Vec<RuleLine>, String> {
    let worktree = kit.worktree(&tool.name);
    let listed = git(&worktree, &["ls-tree", "-r", "--name-only", "-z", &tool.repo.base])?;
    let excluded = tool.globs(&tool.rules.exclude)?;
    let removals = tool.globs(&tool.rules.remove_paths)?;
    let files: Vec<String> = listed.split('\0').filter(|p| !p.is_empty() && !removals.is_match(p) && !excluded.is_match(p)).map(str::to_string).collect();
    let mut tree = Tree::new(tree_root);
    text_rules(tool, &mut tree, &files, &mut Report::default())
}

fn replace_rule(tool: &Tool, rule: &Replace, tree: &mut Tree<'_>, files: &[String]) -> Result<RuleLine, String> {
    let from = tool.fill(&rule.from);
    let to = tool.fill(&rule.to);
    let only = rule.files.as_ref().map(|f| tool.globs(f)).transpose()?;
    let skip = tool.globs(&rule.skip)?;
    let named: Vec<String> = rule.files.iter().flatten().map(|name| tool.fill(name)).filter(|name| !name.contains(['*', '?', '['])).collect();
    let mut line = RuleLine { kind: "replace", text: from.clone(), ..RuleLine::default() };
    let mut changed = BTreeSet::new();
    for path in files {
        let wanted = match &only {
            Some(set) => set.is_match(path),
            // With no file list, a literal rule means every Rust file; plain files are named.
            None => path.ends_with(".rs"),
        };
        if !wanted || skip.is_match(path) {
            continue;
        }
        let Some(text) = tree.get(path) else { continue };
        if !text.contains(&from) {
            continue;
        }
        let literal = path.ends_with(".rs") && rule.mode != Mode::Text;
        let (new, n) = if literal {
            replace_in_literals(text, &from, &to, rule.mode).map_err(|e| format!("{path}: {e}"))?
        } else {
            (text.replace(&from, &to), text.matches(&from).count())
        };
        let is_named = named.contains(path);
        if literal && n == 0 {
            // Stopping on the named kind is `apply`'s job: a rule that quietly does nothing can leave a
            // safety setting undone. A broad pattern often meets a name that is only in a comment.
            if is_named { line.unreached_named.push(path.clone()) } else { line.unreached_broad.push(path.clone()) }
        }
        if literal && is_named && !to.contains(&from) && new.lines().any(|l| l.contains(&from) && !l.trim_start().starts_with("//")) {
            line.left_in_code.push(path.clone());
        }
        if n > 0 {
            tree.set(path, new);
            line.hits += n;
            changed.insert(path.clone());
        }
    }
    line.named_untouched = named.into_iter().filter(|name| !changed.contains(name)).collect();
    Ok(line)
}

/// Replaces `from` inside string literals only, or only in literals that are exactly `from`.
pub fn replace_in_literals(src: &str, from: &str, to: &str, mode: Mode) -> Result<(String, usize), String> {
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    let mut hits = 0;
    for range in lex::string_literals(src)? {
        let literal = &src[range.clone()];
        out.push_str(&src[at..range.start]);
        let matched = if mode == Mode::Whole { lex::inner(literal) == from } else { literal.contains(from) };
        if matched {
            hits += literal.matches(from).count();
            out.push_str(&literal.replace(from, to));
        } else {
            out.push_str(literal);
        }
        at = range.end;
    }
    out.push_str(&src[at..]);
    Ok((out, hits))
}

fn set_toml(text: &str, keys: &[String], value: &str) -> Result<String, String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    set_in_table(doc.as_table_mut(), keys, value)?;
    Ok(doc.to_string())
}

fn drop_tables(text: &str, array: &str, key: &str, prefix: &str) -> Result<(String, usize), String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let tables = doc.get_mut(array).and_then(toml_edit::Item::as_array_of_tables_mut).ok_or_else(|| format!("no array of tables {array}"))?;
    let before = tables.len();
    tables.retain(|t| !t.get(key).and_then(toml_edit::Item::as_str).is_some_and(|v| v.starts_with(prefix)));
    let dropped = before - tables.len();
    Ok((doc.to_string(), dropped))
}

/// Walks `keys` down from `table`; a key naming an array of tables takes the next key as its index.
fn set_in_table(table: &mut dyn toml_edit::TableLike, keys: &[String], value: &str) -> Result<(), String> {
    let (key, rest) = keys.split_first().ok_or("toml_set needs a path")?;
    if rest.is_empty() {
        table.insert(key, toml_edit::value(value));
        return Ok(());
    }
    let item = table.get_mut(key).ok_or_else(|| format!("no key {key}"))?;
    if let Some(array) = item.as_array_of_tables_mut() {
        let (index, rest) = rest.split_first().ok_or_else(|| format!("{key} needs an index"))?;
        let i: usize = index.parse().map_err(|_| format!("{key}: {index} isn't an index"))?;
        let element = array.get_mut(i).ok_or_else(|| format!("{key} has no entry {i}"))?;
        return set_in_table(element, rest, value);
    }
    set_in_table(item.as_table_like_mut().ok_or_else(|| format!("{key} isn't a table"))?, rest, value)
}

pub fn tracked_files(root: &Path) -> Result<Vec<String>, String> {
    let output = git(root, &["ls-files", "-z"])?;
    Ok(output.split('\0').filter(|s| !s.is_empty()).map(str::to_string).collect())
}

pub fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git").arg("-c").arg("safe.directory=*").arg("-C").arg(dir).args(args).output().map_err(|e| format!("git: {e}"))?;
    if !output.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn remove_empty_parents(root: &Path, path: &str) {
    let mut dir = Path::new(path).parent();
    while let Some(d) = dir.filter(|d| !d.as_os_str().is_empty()) {
        // Fails, harmlessly, as soon as a folder still holds something.
        if std::fs::remove_dir(root.join(d)).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// A file as text, or `None` for anything that isn't (images, fonts).
pub fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PDF's scripts-off rules once did nothing and said nothing: they changed code in literal mode.
    #[test]
    fn a_rule_that_cant_reach_code_in_a_file_it_names_is_reported_and_stops_apply() {
        let dir = std::env::temp_dir().join(format!("brandkit-unreached-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.rs"), "fn f(s: &mut S) { s.off = !on; }\n").unwrap();
        let tool = Kit::load().unwrap().tool("pdfcraft").unwrap();
        let files = vec!["src/a.rs".to_string()];
        let mut rule: Replace = toml::from_str("files = [\"src/a.rs\"]\nfrom = \"s.off = !on;\"\nto = \"s.off = on;\"\n").unwrap();
        let line = replace_rule(&tool, &rule, &mut Tree::new(&dir), &files).unwrap();
        assert_eq!((line.hits, line.unreached_named.as_slice()), (0, files.as_slice()));
        rule.mode = Mode::Text;
        let line = replace_rule(&tool, &rule, &mut Tree::new(&dir), &files).unwrap();
        assert_eq!((line.hits, line.unreached_named.len()), (1, 0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn replacement_leaves_names_and_comments_alone() {
        let src = "// GridCraft\nfn gridcraft() { let s = \"About GridCraft\"; gridcraft_core::x(\"GridCraft\"); }\n";
        let (out, hits) = replace_in_literals(src, "GridCraft", "Freehold Grid", Mode::Literal).unwrap();
        assert_eq!(out, "// GridCraft\nfn gridcraft() { let s = \"About Freehold Grid\"; gridcraft_core::x(\"Freehold Grid\"); }\n");
        assert_eq!(hits, 2);
    }

    #[test]
    fn whole_mode_only_takes_a_literal_that_is_exactly_the_text() {
        let src = "f(\"gridcraft\", \"gridcraft.ui\");\n";
        let (out, hits) = replace_in_literals(src, "gridcraft", "x", Mode::Whole).unwrap();
        assert_eq!(out, "f(\"x\", \"gridcraft.ui\");\n");
        assert_eq!(hits, 1);
    }

    #[test]
    fn tables_are_dropped_by_a_key_prefix_and_the_rest_stay_as_written() {
        let text = "# top\n[[asset]]\npath = \"docs/brand/a.png\"\n\n[[asset]]\npath = \"assets/b.png\" # kept\n";
        let (new, dropped) = drop_tables(text, "asset", "path", "docs/brand/").unwrap();
        assert_eq!(dropped, 1);
        assert!(!new.contains("docs/brand"), "{new}");
        assert!(new.contains("path = \"assets/b.png\" # kept"), "{new}");
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let src = "f(\"GridCraft\");\n";
        let (once, _) = replace_in_literals(src, "GridCraft", "Freehold Grid", Mode::Literal).unwrap();
        let (twice, hits) = replace_in_literals(&once, "GridCraft", "Freehold Grid", Mode::Literal).unwrap();
        assert_eq!(once, twice);
        assert_eq!(hits, 0);
    }
}
