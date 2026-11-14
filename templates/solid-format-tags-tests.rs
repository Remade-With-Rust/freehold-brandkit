//! Freehold: the format tags a Freehold Solid build writes, and the ones it still reads. Designs and
//! drawings saved by SolidCraft (`solidcraft/N`, `solidcraft-drawing/N`) and by SolveCraft
//! (`solvecraft/N`) keep opening; new files carry only the Freehold tags. Each test fails if the
//! rename, or the read of an old tag, ever does nothing.

use super::*;

#[test]
fn new_designs_and_drawings_carry_the_freehold_tags() {
    assert_eq!(format_string(FORMAT), format!("freehold-solid/{FORMAT}"));
    assert_eq!(DRAWING.format_string(DRAWING.current()), format!("freehold-solid-drawing/{}", DRAWING.current()));
    assert!(!format_string(FORMAT).contains("solidcraft") && !DRAWING.format_string(1).contains("solidcraft"));
}

#[test]
fn solidcraft_and_solvecraft_tags_still_read() {
    for n in [1, 21, FORMAT] {
        assert_eq!(version_of(&format!("solidcraft/{n}")), Some(n), "SolidCraft's design tag");
        assert_eq!(version_of(&format!("solvecraft/{n}")), Some(n), "SolveCraft's design tag");
        assert_eq!(version_of(&format!("freehold-solid/{n}")), Some(n), "Freehold's design tag");
    }
    assert_eq!(DRAWING.version_of("solidcraft-drawing/1"), Some(1), "SolidCraft's drawing tag");
    assert_eq!(DRAWING.version_of("freehold-solid-drawing/1"), Some(1));
    assert_eq!(DRAWING.version_of("solidcraft/1"), None, "a design tag is not a drawing's");
    assert_eq!(version_of("solidcraft-drawing/1"), None, "a drawing tag is not a design's");
}
