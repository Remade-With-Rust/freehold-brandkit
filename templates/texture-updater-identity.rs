//! FH-21, the updater's identity. Upstream TextureCraft names itself `texturecraft` / "TextureCraft"
//! (developer storytold) in `UPDATE_APP`; {display} overrides id, name and developer (Photo's rule),
//! so the update prompt names {display} and an approved-release file (`FREEHOLD_APPROVED_RELEASE`,
//! `app: "{gui_bin}"`) is taken as this program's, not refused as another tool's (the gap
//! EffectCraft's first Freehold build had). Written by brandkit.

#[test]
fn the_updater_knows_freehold_texture_by_its_own_id() {
    let app = &texturecraft_ui_egui::UPDATE_APP;
    assert_eq!(app.id, "{gui_bin}");
    assert_eq!(app.name, "{display}");
    assert_eq!(app.developer, "{company}");
    assert!(app.repo.starts_with("freehold/"), "{}", app.repo);
}
