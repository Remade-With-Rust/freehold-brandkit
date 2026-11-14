//! Freehold: settings profiles and shortcut files are exported with Freehold's format names, and the
//! ones SolidCraft (and SolveCraft) exported still import. Each test fails if the rename, or the read
//! of the old name, ever does nothing.

use serde_json::json;

#[test]
fn settings_profiles_export_the_freehold_format_and_solidcraft_ones_import() {
    assert_eq!(solidcraft_ui_egui::settings_profiles::FORMAT, "freehold-solid-profile/1");
    for format in ["freehold-solid-profile/1", "solidcraft-profile/1"] {
        let kept = solidcraft_ui_egui::settings_profiles::sanitize(&json!({"format": format, "name": "Laptop"}));
        assert!(kept.is_ok(), "{format}: {kept:?}");
    }
    assert!(solidcraft_ui_egui::settings_profiles::sanitize(&json!({"format": "other-profile/1", "name": "Laptop"})).is_err());
}

#[test]
fn shortcuts_export_the_freehold_format_and_older_files_import() {
    let mut app = solidcraft_ui_egui::SolveApp::new(solidcraft_engine::Session::default(), solidcraft_ui_egui::Services::default());
    let exported = solidcraft_ui_egui::toolbar_custom::export(&app);
    assert_eq!(exported["format"], "freehold-solid-shortcuts/1");
    for format in ["freehold-solid-shortcuts/1", "solidcraft-shortcuts/1", "solvecraft-shortcuts/1"] {
        let mut file = exported.clone();
        file["format"] = json!(format);
        assert!(solidcraft_ui_egui::toolbar_custom::import(&mut app, &file).is_ok(), "{format}");
    }
    let mut other = exported.clone();
    other["format"] = json!("other-shortcuts/1");
    assert!(solidcraft_ui_egui::toolbar_custom::import(&mut app, &other).is_err());
}
