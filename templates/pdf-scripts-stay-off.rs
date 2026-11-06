//! Freehold: scripts in a file stay off until a person turns them on (FH-21). In its own test program,
//! because the setting is for the whole process.

use pdfcraft_engine::Session;

#[test]
fn scripts_stay_off_until_a_person_chooses() {
    assert!(Session::new().javascript(), "upstream's default, for a program that doesn't say");
    pdfcraft_engine::js::start_with_scripts_off();
    let mut session = Session::new();
    assert!(!session.javascript(), "off from the start");
    session.set_javascript(true);
    assert!(session.javascript(), "a person's choice wins");
    session.set_javascript(false);
    assert!(!session.javascript());
}
