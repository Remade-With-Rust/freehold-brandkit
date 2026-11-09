//! Freehold (Tim, 2026-11-07 and 2026-11-08): names in saved files and Light's own file types move to
//! Freehold. A file written by Freehold Light carries only the new names; a file the old app wrote still
//! opens, and saved again comes out with the new names. A person's photos are never written.
//!
//! Each test here fails if the rule that reads the old name does nothing.

use std::path::{Path, PathBuf};

use lightcraft_engine::Session;
use serde_json::{Value, json};

const OLD_XMP_NS: &str = concat!("http://ns.", "light", "craft.app/lc/1.0/");
const NEW_XMP_NS: &str = "http://ns.mata.network/freehold-light/1.0/";

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("freehold-light-names-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_png(path: &Path, seed: u8) {
    let (w, h) = (40usize, 24usize);
    let data: Vec<[u8; 4]> = (0..w * h).map(|i| [(i % w * 6) as u8, (i / w * 9) as u8, seed, 255]).collect();
    let img = lightcraft_raster::Rgba8 { width: w, height: h, data };
    let bytes = lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&img), &lightcraft_codecs::EncodeMeta::default()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn library(dir: &Path) -> Session {
    let mut s = Session::new().with_fs();
    s.open_library(dir, false).unwrap();
    s
}

fn only_photo(s: &Session, name: &str) -> lightcraft_catalog::PhotoId {
    s.catalog.photos().find(|p| p.file_name == name).unwrap().id
}

/// The old app's sidecar: the same packet under its namespace and prefix.
fn as_old_sidecar(new: &str) -> String {
    new.replace(NEW_XMP_NS, OLD_XMP_NS).replace("xmlns:fhlight=", "xmlns:lc=").replace("<fhlight:", "<lc:").replace("</fhlight:", "</lc:")
}

#[test]
fn xmp_sidecars_are_written_under_the_freehold_namespace_and_old_ones_still_read() {
    let src = temp_dir("xmp-src");
    let lib = temp_dir("xmp-lib");
    write_png(&src.join("dune.png"), 1);
    write_png(&src.join("old.png"), 1);
    let originals = |dir: &Path| [std::fs::read(dir.join("dune.png")).unwrap(), std::fs::read(dir.join("old.png")).unwrap()];
    let before = originals(&src);

    // A fresh sidecar: the new namespace and prefix only.
    let mut s = library(&lib);
    s.execute("library.import", &json!({"paths": [src.join("dune.png").to_string_lossy()]})).unwrap();
    let id = only_photo(&s, "dune.png");
    s.execute("library.select", &json!({"ids": [id.0]})).unwrap();
    s.execute("photo.rate", &json!({"rating": 4})).unwrap();
    s.execute("develop.set", &json!({"control": "light.exposure", "value": 0.8})).unwrap();
    s.execute("develop.set", &json!({"control": "effects.clarity", "value": 25})).unwrap();
    let edited = s.catalog.photo(id).unwrap().develop.clone();
    s.execute("photo.saveMetadataToFile", &json!({})).unwrap();
    let fresh = std::fs::read_to_string(src.join("dune.xmp")).unwrap();
    assert!(fresh.contains(NEW_XMP_NS) && fresh.contains("<fhlight:settings>"), "{fresh}");
    assert!(!fresh.contains(OLD_XMP_NS) && !fresh.contains("<lc:") && !fresh.contains("xmlns:lc="), "{fresh}");
    drop(s);

    // The old app's sidecar beside another photo: its edits are read.
    std::fs::write(src.join("old.xmp"), as_old_sidecar(&fresh)).unwrap();
    std::fs::remove_dir_all(&lib).unwrap();
    let mut s = library(&lib);
    s.execute("library.import", &json!({"paths": [src.join("old.png").to_string_lossy()]})).unwrap();
    let old = only_photo(&s, "old.png");
    let p = s.catalog.photo(old).unwrap();
    assert_eq!(p.develop, edited, "the old sidecar's develop settings were read");
    assert_eq!(p.rating, 4);

    // Saved again, it carries only the new names: the old fields are replaced, not kept beside.
    s.execute("library.select", &json!({"ids": [old.0]})).unwrap();
    s.execute("photo.rate", &json!({"rating": 5})).unwrap();
    s.execute("photo.saveMetadataToFile", &json!({})).unwrap();
    let again = std::fs::read_to_string(src.join("old.xmp")).unwrap();
    // The fields are written under the new namespace only. The merge copies what Light doesn't own (here
    // the old packet's xmp:CreatorTool) byte for byte, with its own namespace declarations: an unused
    // declaration of the old namespace may stay there, but no field of it.
    assert!(again.contains(NEW_XMP_NS) && again.contains("<fhlight:settings>"), "{again}");
    assert!(!again.contains("<lc:") && !again.contains(" lc:"), "{again}");
    assert_eq!(again.matches(":settings>").count(), 2, "one settings field, opened and closed: {again}");
    let read = lightcraft_meta::parse_xmp(&again).unwrap();
    assert_eq!(read.properties.get("lc:settings").map(Vec::len), Some(1), "one settings value");
    drop(s);

    assert_eq!(originals(&src), before, "the photos themselves were never written");
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&lib);
}

#[test]
fn the_catalog_is_written_as_freehold_lights_and_an_old_one_opens() {
    let src = temp_dir("cat-src");
    let lib = temp_dir("cat-lib");
    write_png(&src.join("a.png"), 3);
    let photo = std::fs::read(src.join("a.png")).unwrap();
    let mut s = library(&lib);
    s.execute("library.import", &json!({"paths": [src.join("a.png").to_string_lossy()]})).unwrap();
    s.close_library().unwrap();
    drop(s);
    let snap = lib.join("catalog.snap");
    let text = std::fs::read_to_string(&snap).unwrap();
    assert!(text.starts_with("{\"format\":\"freehold-light-catalog\""), "{}", &text[..text.len().min(80)]);

    // The old app's catalog: the same snapshot under its format name.
    std::fs::write(&snap, text.replacen("\"format\":\"freehold-light-catalog\"", concat!("\"format\":\"", "light", "craft-catalog\""), 1)).unwrap();
    let mut s = library(&lib);
    assert_eq!(s.catalog.photos().count(), 1, "the old catalog opened");
    let id = only_photo(&s, "a.png");
    s.execute("library.select", &json!({"ids": [id.0]})).unwrap();
    s.execute("photo.rate", &json!({"rating": 3})).unwrap();
    s.close_library().unwrap();
    drop(s);
    let text = std::fs::read_to_string(&snap).unwrap();
    assert!(text.starts_with("{\"format\":\"freehold-light-catalog\""), "saved again with the new name");
    assert_eq!(std::fs::read(src.join("a.png")).unwrap(), photo, "the photo was never written");
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&lib);
}

#[test]
fn presets_are_exported_as_free_light_preset_and_old_lcpreset_files_import() {
    let src = temp_dir("preset-src");
    let lib = temp_dir("preset-lib");
    write_png(&src.join("p.png"), 5);
    let mut s = library(&lib);
    s.execute("library.import", &json!({"paths": [src.join("p.png").to_string_lossy()]})).unwrap();
    let id = only_photo(&s, "p.png");
    s.execute("library.select", &json!({"ids": [id.0], "active": id.0})).unwrap();
    s.execute("develop.set", &json!({"control": "light.exposure", "value": 0.5})).unwrap();
    s.execute("preset.create", &json!({"name": "Warm", "group": "Mine"})).unwrap();
    let r = s.execute("preset.export", &json!({"path": src.join("Warm").to_string_lossy(), "group": "Mine"})).unwrap();
    let path = PathBuf::from(r["path"].as_str().unwrap());
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("free-light-preset"), "{r}");
    let fresh = std::fs::read_to_string(&path).unwrap();
    assert!(fresh.contains("\"freehold-light.preset\"") && !fresh.contains(concat!("\"light", "craft.preset\"")), "{fresh}");

    // The old app's file: its extension and format tag.
    let old = src.join("Old.lcpreset");
    std::fs::write(&old, fresh.replace("\"freehold-light.preset\"", concat!("\"light", "craft.preset\"")).replace("Warm", "Older")).unwrap();
    let r = s.execute("preset.import", &json!({"paths": [old.to_string_lossy()]})).unwrap();
    assert_eq!(r["imported"].as_array().map(Vec::len), Some(1), "{r}");
    assert_eq!(r["failed"].as_array().map(Vec::len), Some(0), "{r}");
    let r = s.execute("preset.export", &json!({"path": src.join("Again").to_string_lossy(), "group": "Mine"})).unwrap();
    let again = std::fs::read_to_string(r["path"].as_str().unwrap()).unwrap();
    assert!(again.contains("Older") && again.contains("\"freehold-light.preset\"") && !again.contains(concat!("light", "craft.preset")), "{again}");
    // A folder of presets: the old app's file in it is still found.
    let pack = src.join("pack");
    std::fs::create_dir_all(&pack).unwrap();
    std::fs::copy(&old, pack.join("Pack.lcpreset")).unwrap();
    let found = lightcraft_engine::presets::expand_preset_paths(&[pack.to_string_lossy().into_owned()]);
    assert_eq!(found.len(), 1, "an old preset file is still found in a folder: {found:?}");
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&lib);
}

#[test]
fn print_templates_and_curves_are_written_under_the_new_names_and_old_ones_import() {
    let dir = temp_dir("templates");
    let mut s = Session::new();
    s.execute("print.template.save", &json!({"name": "Proofs"})).unwrap();
    let r = s.execute("print.template.export", &json!({"name": "Proofs", "path": dir.join("Proofs").to_string_lossy()})).unwrap();
    let path = PathBuf::from(r["path"].as_str().unwrap_or_default());
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("free-light-print"), "{r}");
    let fresh = std::fs::read_to_string(&path).unwrap();
    assert!(fresh.contains("\"freehold-light.printTemplate\"") && !fresh.contains(concat!("light", "craft.printTemplate")), "{fresh}");
    let old = dir.join("Old.lcprint");
    std::fs::write(&old, fresh.replace("\"freehold-light.printTemplate\"", concat!("\"light", "craft.printTemplate\"")).replace("Proofs", "Contact")).unwrap();
    s.execute("print.template.import", &json!({"path": old.to_string_lossy()})).unwrap();
    let list = s.execute("print.template.list", &json!({})).unwrap();
    assert!(list.to_string().contains("Contact"), "the old template was imported: {list}");

    // Curves: the format tag isn't checked on reading (by upstream either), so this is the write side.
    let old_curve = dir.join("Old.lccurve");
    std::fs::write(&old_curve, concat!("{\"format\": \"light", "craft.curvePresets\", \"version\": 1, \"presets\": [{\"name\": \"Lift\", \"master\": [[0.0, 0.1], [1.0, 1.0]]}]}")).unwrap();
    let r = s.execute("curve.importPresets", &json!({"paths": [old_curve.to_string_lossy()]})).unwrap();
    assert_eq!(r["imported"].as_array().map(Vec::len), Some(1), "{r}");
    let r = s.execute("curve.exportPresets", &json!({"path": dir.join("Curves").to_string_lossy()})).unwrap();
    let path = PathBuf::from(r["path"].as_str().unwrap_or_default());
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("free-light-curve"), "{r}");
    let curves = std::fs::read_to_string(&path).unwrap();
    assert!(curves.contains("\"freehold-light.curvePresets\"") && !curves.contains(concat!("light", "craft.curvePresets")), "{curves}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slideshow_templates_are_saved_under_the_new_tag_and_old_ones_import() {
    let dir = temp_dir("slides");
    let mut s = Session::new();
    s.slide_templates_dir = Some(dir.join("templates"));
    let saved = s.save_slide_template("Evening", false).unwrap();
    let file = std::fs::read_dir(dir.join("templates")).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "json")).unwrap();
    let fresh = std::fs::read_to_string(&file).unwrap();
    assert!(fresh.contains("\"freehold-light.slideshowTemplate\"") && !fresh.contains(concat!("light", "craft.slideshowTemplate")), "{fresh}");
    let old = dir.join("old.json");
    let doc: Value = serde_json::from_str(&fresh).unwrap();
    let mut doc = doc;
    doc["format"] = json!(concat!("light", "craft.slideshowTemplate"));
    doc["name"] = json!("Morning");
    std::fs::write(&old, serde_json::to_vec(&doc).unwrap()).unwrap();
    let (imported, _) = s.import_slide_template(&old).unwrap();
    assert_eq!(imported.name, "Morning", "the old template was imported");
    let _ = saved;
    let _ = std::fs::remove_dir_all(&dir);
}
