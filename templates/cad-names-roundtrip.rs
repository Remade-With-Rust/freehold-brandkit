//! Freehold: {display} writes its own names into a drawing and still reads {old_display}'s. A file
//! with the old names opens the same; a fresh save carries only the new names; an old file saved
//! again comes out with the new names. (`src/freehold_names.rs` lists them.)

use cadcraft_doc::Drawing;
use cadcraft_io::{read_dxf, write_dxf};

/// A drawing that carries every renamed name: the extended-data application and dictionary keys
/// (always written), a header variable of this program's, the built-in font in the standard text
/// style, and a built-in plot device in a page setup.
fn drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    d.header.set_str("FREEHOLDCAD_LAYISO", "[]");
    for l in &mut d.layouts {
        l.page.device = "{display} PDF".into();
    }
    d
}

/// The same file as {old_display} would have written it.
fn as_old(new: &str) -> String {
    new.replace("FREEHOLDCAD", &"cadcraft".to_uppercase()).replace("{display}", &["CAD", "Craft"].concat())
}

fn has_old_name(text: &str) -> bool {
    text.to_ascii_lowercase().contains("cadcraft")
}

#[test]
fn old_names_open_and_every_save_writes_the_new_ones() {
    let new = write_dxf(&drawing());
    assert!(!has_old_name(&new), "a fresh save carries only the new names");
    assert!(new.lines().any(|l| l.trim() == "FREEHOLDCAD"), "the extended-data application is written");
    for name in ["FREEHOLDCAD_HANDSEED", "$FREEHOLDCAD_LAYISO", "{display} Stroke", "{display} PDF"] {
        assert!(new.contains(name), "{name} is written");
    }

    let old = as_old(&new);
    assert!(has_old_name(&old) && !old.contains("FREEHOLDCAD") && !old.contains("{display}"));
    let from_old = read_dxf(old.as_bytes()).expect("a file with the old names opens");
    let from_new = read_dxf(new.as_bytes()).unwrap();
    assert_eq!(from_old, from_new, "and opens as the same drawing");
    assert_eq!(from_old.header.str("FREEHOLDCAD_LAYISO", "missing"), "[]");
    assert!(from_old.layouts.iter().all(|l| l.page.device == "{display} PDF"), "the plot device is the built-in one");

    let resaved = write_dxf(&from_old);
    assert!(!has_old_name(&resaved), "an old file saved again comes out with the new names");
    assert_eq!(resaved, write_dxf(&from_new));
}
