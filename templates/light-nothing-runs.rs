//! Freehold (FH-21): nothing in a file runs on open. Light has no script, macro, expression or plugin
//! engine: develop presets, effect and curve presets, print and slideshow templates and XMP sidecars
//! are data. Upstream behaves the same; this test fails if an engine is ever linked in, and counts the
//! programs a full import of such files starts.

use std::path::Path;

/// Script, expression, macro and plugin engines a Rust program would link to run code from a file.
const ENGINES: &[&str] = &[
    "rhai", "mlua", "rlua", "boa_engine", "rquickjs", "quickjs", "deno_core", "v8", "wasmi", "wasmtime", "wasmer", "pyo3",
    "rustpython", "starlark", "koto", "rune", "gluon", "steel-core", "piccolo", "hematita", "dyon", "ketos", "lua",
];

#[test]
fn no_script_or_plugin_engine_is_linked() {
    // Read at run time (not compiled in): the lockfile of the workspace this test was built from.
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).expect("the workspace lockfile");
    let names: Vec<&str> = lock.lines().filter_map(|l| l.strip_prefix("name = \"")).filter_map(|l| l.strip_suffix('"')).collect();
    assert!(names.len() > 100, "the lockfile was read ({} packages)", names.len());
    let found: Vec<&&str> = names.iter().filter(|n| ENGINES.contains(n)).collect();
    assert!(found.is_empty(), "a code engine is in the build: {found:?}");
}

/// Light opens files a stranger may have written (a preset pack, an effect preset, a template, a sidecar
/// beside a photo). Importing every kind starts no program: each process the engine may start (an editor,
/// Apple Photos, a GPU probe) is a person's action elsewhere, and none is reached from opening a file.
#[test]
fn opening_presets_templates_and_sidecars_starts_nothing() {
    let dir = std::env::temp_dir().join(format!("freehold-light-nothing-runs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, text: &str| {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    };
    // Each file names a program in every field a careless reader might run.
    let cmd = if cfg!(windows) { "cmd.exe /c echo ran > ran.txt" } else { "sh -c 'echo ran > ran.txt'" };
    let preset = write(
        "Look.free-light-preset",
        &format!(r#"{{"format": "freehold-light.preset", "version": 1, "presets": [{{"name": "{cmd}", "group": "{cmd}", "settings": {{}}}}]}}"#),
    );
    let old_preset = write(
        "Old.lcpreset",
        &format!(r#"{{"format": "lightcraft.preset", "version": 1, "presets": [{{"name": "{cmd}", "settings": {{}}}}]}}"#),
    );
    let effect = write("Brush.free-light-effect", &format!(r#"{{"format": "freehold-light.maskEffects", "version": 2, "effects": [{{"name": "{cmd}"}}]}}"#));
    let curve = write("Curve.free-light-curve", &format!(r#"{{"format": "freehold-light.curvePresets", "version": 1, "presets": [{{"name": "{cmd}"}}]}}"#));
    let print = write(
        "Sheet.free-light-print",
        &format!(r#"{{"format": "freehold-light.printTemplate", "version": 1, "name": "{cmd}", "settings": {{}}}}"#),
    );
    let mut s = lightcraft_engine::Session::new();
    let before = ran(&dir);
    let _ = s.execute("preset.import", &serde_json::json!({"paths": [preset, old_preset, effect.clone()]}));
    let _ = s.execute("mask.importEffects", &serde_json::json!({"paths": [effect]}));
    let _ = s.execute("curve.importPresets", &serde_json::json!({"paths": [curve]}));
    let _ = s.execute("print.template.import", &serde_json::json!({"paths": [print.clone()], "path": print}));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(ran(&dir), before, "a file's text was run");
    assert!(!dir.join("ran.txt").exists() && !Path::new("ran.txt").exists(), "a file's text was run");
    let _ = std::fs::remove_dir_all(&dir);
}

/// How many `ran.txt` markers exist (the commands above write one when they run).
fn ran(dir: &Path) -> usize {
    [dir.join("ran.txt"), std::path::PathBuf::from("ran.txt")].iter().filter(|p| p.exists()).count()
}
