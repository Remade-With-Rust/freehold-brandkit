//! Freehold: no absolute paths in the files a document travels in (the user's rule, first decided for Freehold
//! Texture's meshes). Where a package names another file on the host (a graph or function instance of another
//! `.sbs` package, a bitmap resource that couldn't be read and stays linked):
//!
//! - a file inside the package's folder is stored relative to the package (`libs/noise.sbs`);
//! - a file anywhere else is stored as its file name only (`noise.sbs`): no folders, drive or user name;
//! - writes that belong to no folder (the source package inside a `.mcmat`, recovery bytes) store file names only;
//! - library aliases (`sbs://`) and other `scheme://` names are not host paths and stay as they are;
//! - on open, a stored name is looked for beside the package (as upstream resolves relative names); one that
//!   can't be found is asked for once in the desktop app (`file.locatePackage`, which agents can't run: every
//!   `file.*` command is refused to them), then stored by the same rule on the next save;
//! - old files with absolute paths still open (the absolute path is followed), and the next save strips it.
//!
//! `.free-material` archives already carry every dependency and resource inside them (upstream), and `.mcmat`
//! manifests name only their own entries. Recent files and the last folder are app settings, never written into a
//! document. Written by brandkit.

use crate::commands::{CommandSpec, bad, has_package, strp};
use crate::{Result, Session};
use materialcraft_core::Package;
use serde_json::{Value as J, json};
use std::path::Path;

/// How `source` (a host path, as the session holds it: absolute) is stored in a file saved at `owner`.
pub fn stored(owner: Option<&str>, source: &str) -> String {
    if source.is_empty() || source.contains("://") {
        return source.to_string();
    }
    let source_path = crate::document_path::normalize(source);
    if let Some(owner) = owner {
        let owner = crate::document_path::normalize(owner);
        if let Some(folder) = Path::new(&owner).parent()
            && let Ok(inside) = Path::new(&source_path).strip_prefix(folder)
            && !inside.as_os_str().is_empty()
        {
            return inside.to_string_lossy().replace('\\', "/");
        }
    }
    Path::new(&source_path).file_name().map_or_else(|| source.to_string(), |name| name.to_string_lossy().into_owned())
}

/// Every host path `package` names, stored by [`stored`] for a file saved at `owner` (`None`: no folder).
pub fn store_references(package: &mut Package, owner: Option<&str>) {
    for resource in &mut package.resources {
        if !resource.source.is_empty() {
            resource.source = stored(owner, &resource.source);
        }
    }
    for instance in package.graphs.iter_mut().flat_map(|graph| graph.instances_mut()) {
        if !instance.package.is_empty() {
            instance.package = stored(owner, &instance.package);
        }
    }
}

/// Packages the session's active package refers to that couldn't be loaded (library aliases aside).
pub fn missing_packages(s: &Session) -> Vec<String> {
    let mut missing: Vec<String> = s
        .pkg
        .graphs
        .iter()
        .flat_map(|graph| graph.instances())
        .map(|instance| instance.package.clone())
        .filter(|path| !path.is_empty() && !path.contains("://") && !s.pkg.dependencies.contains_key(path) && !s.linked_sources.contains_key(path))
        .collect();
    missing.sort();
    missing.dedup();
    missing
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![crate::cmd!(
        "file.locatePackage",
        "Locate package",
        [],
        None,
        "{missing, path} points every reference to the package `missing` (as `file.open` reported it) at the file `path` and loads it; the next save stores it by Freehold's rule (relative inside the package's folder, else the file name)",
        has_package,
        locate
    )]
}

fn locate(s: &mut Session, p: &J) -> Result<J> {
    const CMD: &str = "file.locatePackage";
    let missing = strp(p, "missing").ok_or_else(|| bad(CMD, "`missing` is required"))?.to_string();
    let path = strp(p, "path").ok_or_else(|| bad(CMD, "`path` is required"))?;
    let target = crate::document_path::normalize(path);
    if !Path::new(&target).is_file() {
        return Err(bad(CMD, format!("{target} is not a file")));
    }
    let mut references = 0;
    for instance in s.pkg.graphs.iter_mut().flat_map(|graph| graph.instances_mut()) {
        if instance.package == missing {
            instance.package = target.clone();
            references += 1;
        }
    }
    if references == 0 {
        return Err(bad(CMD, format!("nothing refers to `{missing}`")));
    }
    let mut package = s.pkg.clone();
    package.dependencies = s.linked_sources.clone();
    for warning in crate::linked_files::load(&mut package) {
        s.warn(warning);
    }
    s.linked_sources.extend(package.dependencies.clone());
    s.pkg.dependencies.extend(package.dependencies);
    s.refresh_links_from(std::collections::BTreeSet::from([target.clone()]));
    Ok(json!({"missing": missing, "path": target, "references": references, "unresolved": missing_packages(s)}))
}
