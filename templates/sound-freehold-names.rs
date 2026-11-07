//! Freehold: names in saved files and file types move to Freehold (Tim, 2026-11-07). The build writes
//! the new name and still reads the old one, so a file saved by SoundCraft or an earlier Freehold
//! build keeps opening, and it takes the new name only when a person saves it.

use serde_json::json;
use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions, FileFormat, encode};
use soundcraft_engine::{Engine, io};
use soundcraft_model::TrackKind;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const OLD_WORDS: [&str; 2] = ["soundcraft", "scraft"];

fn folder(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("freehold-names-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A session with one audio track, its audio imported from a real file.
fn session_in(dir: &Path) -> Engine {
    let wav = dir.join("tone.wav");
    let tone = AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.25; 4800]] };
    let opts = EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Float32, dither: false, bwf: None };
    std::fs::write(&wav, encode(&tone, &opts).unwrap()).unwrap();
    let mut e = Engine::default();
    e.execute("file.import_audio", &json!({"path": wav.to_str().unwrap()})).unwrap();
    e
}

fn first_track(e: &Engine) -> u64 {
    e.session().tracks.iter().find(|t| t.kind == TrackKind::Audio).expect("an audio track").id.0.into()
}

/// Every file name under `dir`, and the text of every session-like file, holds no old name.
fn assert_no_old_names(dir: &Path) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            assert_no_old_names(&p);
            continue;
        }
        let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
        if name.ends_with(".wav") {
            continue;
        }
        for w in OLD_WORDS {
            assert!(!name.contains(w), "{} carries {w}", p.display());
            let text = std::fs::read_to_string(&p).unwrap_or_default().to_lowercase();
            assert!(!text.contains(w), "{} holds {w}", p.display());
        }
    }
}

#[test]
fn sessions_open_under_the_old_extension_and_save_under_the_new_one() {
    // A fresh save carries only the new name.
    let fresh = folder("fresh");
    let mut e = session_in(&fresh);
    io::save_session(&mut e, fresh.join("Song").to_str().unwrap()).unwrap();
    assert!(fresh.join("Song.fhsound").is_file(), "a session saved without an extension gets the new one");
    std::fs::remove_file(fresh.join("tone.wav")).unwrap();
    assert_no_old_names(&fresh);

    // A session under the old extension opens, and Save writes the new name beside it.
    let old = folder("old");
    let mut e = session_in(&old);
    io::save_session(&mut e, old.join("Song.scraft").to_str().unwrap()).unwrap();
    let before = std::fs::read(old.join("Song.scraft")).unwrap();
    let mut opened = Engine::default();
    io::open_session(&mut opened, old.join("Song.scraft")).unwrap();
    assert_eq!(opened.session().tracks.iter().filter(|t| t.kind == TrackKind::Audio).count(), 1, "it opens with its track");
    let target = opened.path.clone().expect("a save target");
    assert!(target.ends_with("Song.fhsound"), "{target}");
    opened.execute("session.save", &json!({})).unwrap();
    assert!(old.join("Song.fhsound").is_file(), "saved again, it comes out with the new name");
    assert_eq!(std::fs::read(old.join("Song.scraft")).unwrap(), before, "the old file is left as it was");

    // When the new name is already taken, Save keeps to the file that was opened.
    let mut again = Engine::default();
    io::open_session(&mut again, old.join("Song.scraft")).unwrap();
    assert!(again.path.as_deref().is_some_and(|p| p.ends_with("Song.scraft")));
}

#[test]
fn clip_groups_and_track_presets_write_the_new_format_and_read_the_old() {
    let dir = folder("formats");
    let mut e = session_in(&dir);
    let track = first_track(&e);

    let clips: Vec<u64> = e.session().tracks.iter().filter_map(|t| t.playlist()).flat_map(|p| p.clips.iter().map(|c| u64::from(c.id.0))).collect();
    assert!(!clips.is_empty());
    e.execute("file.export_clip_groups", &json!({"path": dir.join("drums").to_str().unwrap(), "clips": clips})).unwrap();
    let group = dir.join("drums.fhsgrp");
    let text = std::fs::read_to_string(&group).expect("a clip group file under the new extension");
    assert!(text.contains("\"freehold-sound.clipgroup\"") && !text.contains("soundcraft"), "{text}");
    let old_group = dir.join("old.scgrp");
    std::fs::write(&old_group, text.replace("freehold-sound.clipgroup", "soundcraft.clipgroup")).unwrap();
    let placed = e.execute("file.import_clip_groups", &json!({"path": old_group.to_str().unwrap()})).unwrap();
    assert!(placed.to_string().len() > 2, "an old clip group file still imports: {placed}");

    let preset = dir.join("vocal.json");
    e.execute("track.save_preset", &json!({"path": preset.to_str().unwrap(), "track": track})).unwrap();
    let text = std::fs::read_to_string(&preset).unwrap();
    assert!(text.contains("\"freehold-sound-track-preset\"") && !text.contains("soundcraft"), "{text}");
    let old_preset = dir.join("old-vocal.json");
    std::fs::write(&old_preset, text.replace("freehold-sound-track-preset", "soundcraft-track-preset")).unwrap();
    e.execute("track.load_preset", &json!({"path": old_preset.to_str().unwrap(), "track": track})).expect("an old track preset still loads");
    e.execute("track.save_preset", &json!({"path": old_preset.to_str().unwrap(), "track": track})).unwrap();
    assert!(std::fs::read_to_string(&old_preset).unwrap().contains("\"freehold-sound-track-preset\""), "saved again, it carries the new name");
}

#[test]
fn bundles_carry_the_new_names_and_old_bundles_open() {
    let dir = folder("bundle");
    let e = session_in(&dir);
    let (bytes, _) = io::session_bundle(e.session()).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let names: Vec<String> = (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert!(names.iter().any(|n| n.ends_with(".fhsound")) && !names.iter().any(|n| n.contains("scraft")), "{names:?}");

    // The same bundle as the old build wrote it: the session inside under `.scraft`.
    let mut old = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        old.start_file(f.name().unwrap().replace(".fhsound", ".scraft"), stored).unwrap();
        old.write_all(&data).unwrap();
    }
    let old = old.finish().unwrap().into_inner();
    let mut opened = Engine::default();
    io::open_session_bytes(&mut opened, "Song.scraftz", &old).expect("an old bundle opens");
    assert_eq!(opened.session().tracks.iter().filter(|t| t.kind == TrackKind::Audio).count(), 1);
    assert!(opened.path.as_deref().is_some_and(|p| p.ends_with(".fhsoundz")), "{:?}", opened.path);
}
