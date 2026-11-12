//! Freehold: Material's own package archive carries Freehold's name (`.free-material`) and the old app's
//! (`.mcraft`) still opens. A file takes the new name only when a person saves it; the old file is left as it
//! was. `.sbs` (the default save) and `.mcmat` are unchanged.

use materialcraft_engine::{execute, sample_session};
use serde_json::{Value, json};

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("freehold-material-names-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn path_of(v: &Value) -> String {
    v["path"].as_str().unwrap().to_string()
}

#[test]
fn the_archive_extension_is_freeholds_and_the_old_one_is_known() {
    assert_eq!(materialcraft_engine::formats::project::EXT, "free-material");
    assert_eq!(materialcraft_engine::formats::project::OLD_EXT, "mcraft");
    assert!(materialcraft_engine::file_cmds::is_mcraft("a.free-material"));
    assert!(materialcraft_engine::file_cmds::is_mcraft("a.MCRAFT"));
    assert!(!materialcraft_engine::file_cmds::is_mcraft("a.sbs"));
}

#[test]
fn an_old_archive_opens_and_saving_it_again_writes_the_new_name_beside_it() {
    let d = dir("old");
    let old = d.join("Old Surface.mcraft");
    let mut s = sample_session();
    execute(&mut s, "file.new", &json!({"template": "empty", "name": "Old"})).unwrap();
    // A typed old name is kept: an archive under the old app's extension.
    let written = path_of(&execute(&mut s, "file.saveAs", &json!({"path": old.to_str().unwrap()})).unwrap());
    assert_eq!(std::path::Path::new(&written), old.as_path());
    let before = std::fs::read(&old).unwrap();

    let mut s = sample_session();
    execute(&mut s, "file.open", &json!({"path": old.to_str().unwrap()})).unwrap();
    let saved = path_of(&execute(&mut s, "file.save", &json!({})).unwrap());
    let new = d.join("Old Surface.free-material");
    assert_eq!(std::path::Path::new(&saved), new.as_path());
    assert!(new.is_file());
    assert_eq!(std::fs::read(&old).unwrap(), before, "the old file is untouched");

    let mut s = sample_session();
    execute(&mut s, "file.open", &json!({"path": new.to_str().unwrap()})).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}
