//! Freehold: the names a Freehold Solid build writes into a design container, and the ones it still
//! reads. A container saved by SolidCraft (`solidcraft-container/1`, `solidcraft/N`, its caches) opens,
//! with its thumbnail; a new one carries no upstream name. Each test fails if the rename, or the read of
//! the old name, ever does nothing.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use solidcraft_doc::Document;

use super::{DesignCompression, read_design_thumbnail, write_design_container_with_thumbnail};

fn parts(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut entry = zip.by_index(i).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            (name, bytes)
        })
        .collect()
}

fn package(parts: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn png() -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(240u32.to_be_bytes());
    png.extend(150u32.to_be_bytes());
    png
}

fn container() -> (Document, Vec<u8>) {
    let doc = Document::from_json(&Document::new("Bracket").to_json()).unwrap();
    let bytes = write_design_container_with_thumbnail(&doc, DesignCompression::Fast, None, None, Some(&png())).unwrap();
    (doc, bytes)
}

/// Every text part of a new container names Freehold, never SolidCraft or SolveCraft.
#[test]
fn a_new_container_carries_only_freehold_names() {
    let (_, bytes) = container();
    let entries = parts(&bytes);
    let marker: Value = serde_json::from_slice(&entries["container.json"]).unwrap();
    assert_eq!(marker["format"], "freehold-solid-container/1");
    let document: Value = serde_json::from_slice(&entries["document.json"]).unwrap();
    assert!(document["format"].as_str().unwrap().starts_with("freehold-solid/"), "{}", document["format"]);
    let thumbnail: Value = serde_json::from_slice(&entries["cache/thumbnail.json"]).unwrap();
    assert_eq!(thumbnail["format"], "freehold-solid-thumbnail/1");
    for (name, data) in &entries {
        if name.ends_with(".json") {
            let text = String::from_utf8_lossy(data).to_lowercase();
            assert!(!text.contains("solidcraft") && !text.contains("solvecraft"), "{name}: {text}");
        }
    }
}

/// A container with SolidCraft's marker and thumbnail key opens, the same design, with its thumbnail.
#[test]
fn a_solidcraft_container_still_opens_with_its_thumbnail() {
    let (doc, bytes) = container();
    let mut entries = parts(&bytes);
    entries.insert("container.json".into(), serde_json::to_vec(&json!({"format": "solidcraft-container/1"})).unwrap());
    let mut key: Value = serde_json::from_slice(&entries["cache/thumbnail.json"]).unwrap();
    key["format"] = json!("solidcraft-thumbnail/1");
    entries.insert("cache/thumbnail.json".into(), serde_json::to_vec(&key).unwrap());
    let old = package(&entries);
    assert_eq!(crate::read_design(&old).unwrap(), doc, "SolidCraft's container opens as the same design");
    assert_eq!(read_design_thumbnail(&old), Some(png()), "and keeps its thumbnail");
}

/// A design tagged as SolidCraft writes it (`solidcraft/N`) opens as the same design.
#[test]
fn a_solidcraft_design_tag_still_opens() {
    let (doc, bytes) = container();
    let mut entries = parts(&bytes);
    entries.insert("container.json".into(), serde_json::to_vec(&json!({"format": "solidcraft-container/1"})).unwrap());
    let mut document: Value = serde_json::from_slice(&entries["document.json"]).unwrap();
    let tag = document["format"].as_str().unwrap().replace("freehold-solid/", "solidcraft/");
    assert!(tag.starts_with("solidcraft/"), "{tag}");
    document["format"] = json!(tag);
    entries.insert("document.json".into(), serde_json::to_vec(&document).unwrap());
    assert_eq!(crate::read_design(&package(&entries)).unwrap(), doc);
}

/// Material libraries are written as Freehold's format, and SolidCraft's still read.
#[test]
fn material_libraries_write_the_freehold_format_and_solidcraft_ones_read() {
    use crate::catalog::{Catalog, FORMAT};
    assert_eq!(FORMAT, "freehold-solid-library/2");
    let library = Catalog { format: FORMAT.into(), id: "pack".into(), name: "Pack".into(), entries: Vec::new() };
    let bytes = library.encode().unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("solidcraft"));
    let old = String::from_utf8(bytes).unwrap().replace("freehold-solid-library/2", "solidcraft-library/2");
    assert_eq!(Catalog::decode(old.as_bytes()).unwrap().name, "Pack", "SolidCraft's library reads");
    let other = old.replace("solidcraft-library/2", "other-library/2");
    assert!(Catalog::decode(other.as_bytes()).is_err());
}
