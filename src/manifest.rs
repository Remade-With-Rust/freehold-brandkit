//! `brand.toml` (names, ids, URLs, credit text) and `tools/<repo>.toml` (what to change in a repo),
//! with `tools/_common.toml` applied first to every tool repo.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brand {
    /// Inputs still awaiting Tim. A build can't ship while this list has anything in it.
    pub placeholders: Vec<String>,
    pub suite: Suite,
    pub guard: Guard,
    pub tools: BTreeMap<String, ToolBrand>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suite {
    pub name: String,
    pub company: String,
    pub copyright: String,
    pub credit: String,
    pub help_url: String,
    pub privacy_url: String,
    pub report_url: String,
    pub apple_team_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Guard {
    /// Forbidden in any letter case, in source and in binaries.
    pub words: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolBrand {
    pub display: String,
    pub gui_bin: String,
    pub cli_bin: String,
    pub app_id: String,
    pub data_folder: String,
    /// The display name upstream uses, in its exact case (`GridCraft`).
    pub old_display: String,
    /// The lowercase id upstream uses (`gridcraft`). Kept in code; not in what a person reads.
    pub old_id: String,
}

/// One repo's rules. Every field is optional so `_common.toml` and a tool file can merge.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Paths neither edited nor guarded.
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub remove_paths: Vec<String>,
    #[serde(default)]
    pub drop_lines: Vec<DropLines>,
    #[serde(default)]
    pub replace: Vec<Replace>,
    #[serde(default)]
    pub toml_set: Vec<TomlSet>,
    #[serde(default)]
    pub toml_drop: Vec<TomlDrop>,
    #[serde(default)]
    pub write: Vec<WriteFile>,
    #[serde(default)]
    pub append: Vec<Append>,
    /// Folders of files (binary too) laid over the tree after the text rules: Freehold's icons.
    #[serde(default)]
    pub copy: Vec<CopyDir>,
    /// Commands to run after the rules, for a file the repo generates itself.
    #[serde(default)]
    pub generate: Vec<Vec<String>>,
    /// Crates whose version in `Cargo.lock` must not move.
    #[serde(default)]
    pub lock_pin: Vec<LockPin>,
    /// Crates moved to a set version in `Cargo.lock`, for a security fix.
    #[serde(default)]
    pub lock_update: Vec<LockPin>,
    /// Source lines the guard allows, each with its reason.
    #[serde(default)]
    pub keep: Vec<Keep>,
    /// Text that must never appear in source: what a documented exception depends on staying true.
    #[serde(default)]
    pub forbid: Vec<Forbid>,
    /// Bytes in a built file the binary guard allows, each with its reason.
    #[serde(default)]
    pub binary_allow: Vec<BinaryAllow>,
}

/// Which repo a manifest works on and where its base comes from.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repo {
    /// The ref `freehold/main` is rebuilt on.
    pub base: String,
    /// A shared library, not a tool: `_common.toml` and `{display}` don't apply.
    #[serde(default)]
    pub library: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropLines {
    pub files: Vec<String>,
    pub contains: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replace {
    pub files: Option<Vec<String>>,
    #[serde(default)]
    pub skip: Vec<String>,
    pub from: String,
    pub to: String,
    /// `literal` (default): only inside Rust string literals, and plainly in other files.
    /// `whole`: only a Rust literal that is exactly `from`. `text`: plainly, in any file.
    #[serde(default)]
    pub mode: Mode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Literal,
    Whole,
    Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlSet {
    pub file: String,
    /// Keys from the root; a number indexes an array of tables (`["bin", "0", "name"]`).
    pub path: Vec<String>,
    pub value: String,
}

/// Removes the tables in an array whose `key` starts with `prefix`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TomlDrop {
    pub file: String,
    pub array: String,
    pub key: String,
    pub prefix: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteFile {
    pub path: String,
    /// A file in `templates/`, with `{display}`-style values filled in.
    pub template: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyDir {
    /// A folder in the kit; `{tool}` is the repo name (`icons/{tool}`). Missing is an error.
    pub from: String,
    /// Where its contents land in the repo, relative to the root ("." for the root itself).
    pub to: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Append {
    pub path: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockPin {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    pub path: String,
    pub contains: Option<String>,
    /// Never read by the tool: required so that no exception goes unexplained.
    #[allow(dead_code)]
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forbid {
    pub files: Vec<String>,
    pub contains: String,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BinaryAllow {
    pub text: String,
    /// Never read by the tool: required so that no exception goes unexplained.
    #[allow(dead_code)]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolFile {
    repo: Repo,
    #[serde(flatten)]
    rules: Rules,
}

pub struct Kit {
    pub home: PathBuf,
    pub brand: Brand,
}

pub struct Tool {
    pub name: String,
    pub repo: Repo,
    pub rules: Rules,
    /// `{name}` values for this repo.
    pub values: Vec<(String, String)>,
    /// This tool's names, or empty for a library.
    pub names: ToolBrand,
}

impl Kit {
    pub fn load() -> Result<Self, String> {
        let home = std::env::var_os("BRANDKIT_HOME").map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")), PathBuf::from);
        let brand: Brand = read_toml(&home.join("brand.toml"))?;
        Ok(Self { home, brand })
    }

    pub fn worktree(&self, repo: &str) -> PathBuf {
        self.home.join("..").join("worktrees").join(repo)
    }

    pub fn tool(&self, name: &str) -> Result<Tool, String> {
        let file: ToolFile = read_toml(&self.home.join("tools").join(format!("{name}.toml")))?;
        let mut rules = Rules::default();
        let (values, names) = if file.repo.library {
            let shared: Rules = read_toml(&self.home.join("tools").join("_library.toml"))?;
            rules.merge(shared);
            (self.suite_values(&ToolBrand::default()), ToolBrand::default())
        } else {
            let names = self.brand.tools.get(name).ok_or_else(|| format!("brand.toml has no [tools.{name}]"))?.clone();
            let common: Rules = read_toml(&self.home.join("tools").join("_common.toml"))?;
            rules.merge(common);
            (self.suite_values(&names), names)
        };
        rules.merge(file.rules);
        Ok(Tool { name: name.to_string(), repo: file.repo, rules, values, names })
    }

    fn suite_values(&self, t: &ToolBrand) -> Vec<(String, String)> {
        let s = &self.brand.suite;
        let mut values = vec![
            ("display", t.display.as_str()),
            ("gui_bin", t.gui_bin.as_str()),
            ("cli_bin", t.cli_bin.as_str()),
            ("app_id", t.app_id.as_str()),
            ("data_folder", t.data_folder.as_str()),
            ("old_display", t.old_display.as_str()),
            ("old_id", t.old_id.as_str()),
            ("suite", s.name.as_str()),
            ("company", s.company.as_str()),
            ("help_url", s.help_url.as_str()),
            ("privacy_url", s.privacy_url.as_str()),
            ("report_url", s.report_url.as_str()),
            ("apple_team_id", s.apple_team_id.as_str()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect::<Vec<_>>();
        // These two are templates themselves.
        let credit = fill(&s.credit, &values);
        let copyright = fill(&s.copyright, &values);
        values.push(("credit".into(), credit));
        values.push(("copyright".into(), copyright));
        values
    }
}

impl Rules {
    fn merge(&mut self, other: Rules) {
        self.exclude.extend(other.exclude);
        self.remove_paths.extend(other.remove_paths);
        self.drop_lines.extend(other.drop_lines);
        self.replace.extend(other.replace);
        self.toml_set.extend(other.toml_set);
        self.toml_drop.extend(other.toml_drop);
        self.write.extend(other.write);
        self.append.extend(other.append);
        self.copy.extend(other.copy);
        self.generate.extend(other.generate);
        self.lock_pin.extend(other.lock_pin);
        self.lock_update.extend(other.lock_update);
        self.keep.extend(other.keep);
        self.forbid.extend(other.forbid);
        self.binary_allow.extend(other.binary_allow);
    }
}

impl Tool {
    pub fn fill(&self, text: &str) -> String {
        fill(text, &self.values)
    }

    /// A value by name; `{credit}` and the like. Empty when the repo has none.
    pub fn value(&self, name: &str) -> &str {
        self.values.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v.as_str())
    }

    pub fn globs(&self, patterns: &[String]) -> Result<GlobSet, String> {
        globs(&patterns.iter().map(|p| self.fill(p)).collect::<Vec<_>>())
    }
}

/// Replaces each `{name}` with its value. Unknown names stay as written, so Rust's own `{}` and
/// `{e}` in a replacement pass through.
pub fn fill(text: &str, values: &[(String, String)]) -> String {
    let mut out = text.to_string();
    for (k, v) in values {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

pub fn globs(patterns: &[String]) -> Result<GlobSet, String> {
    let mut set = GlobSetBuilder::new();
    for p in patterns {
        set.add(Glob::new(p).map_err(|e| format!("bad glob {p}: {e}"))?);
    }
    set.build().map_err(|e| e.to_string())
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}
