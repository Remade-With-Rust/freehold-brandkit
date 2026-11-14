//! FH-21 (Freehold): the control channel listens only when it is started (`--control PORT` or
//! `SOLIDCRAFT_CONTROL_PORT`) or when the person turns on Preferences > Assistant > Let AI agents
//! connect. Upstream turned that preference on for every new install, so the channel opened on a
//! fixed port at every launch. This test fails if the default ever goes back on.

use solidcraft_engine::control_auth::{Listen, plan};
use solidcraft_ui_egui::prefs::Prefs;

#[test]
fn a_new_install_opens_no_control_channel() {
    assert!(!Prefs::default().agent_control, "Let AI agents connect must be off for a new install");
    assert_eq!(plan(None, Prefs::default().agent_control), None, "no port given, nothing listens");
}

#[test]
fn the_channel_listens_when_started_or_turned_on() {
    assert_eq!(plan(Some(27901), Prefs::default().agent_control), Some(Listen::Exact(27901)), "--control PORT starts it");
    assert_eq!(plan(None, true), Some(Listen::Default), "the person's preference starts it");
}

#[test]
fn preferences_saved_without_the_setting_leave_it_off() {
    let mut app = solidcraft_ui_egui::SolveApp::new(solidcraft_engine::Session::default(), solidcraft_ui_egui::Services::default());
    app.load_prefs(&serde_json::json!({ "preferences": { "msaa": 4 } }).to_string());
    assert!(!app.preferences.agent_control);
    app.load_prefs(&serde_json::json!({ "preferences": { "agent_control": true } }).to_string());
    assert!(app.preferences.agent_control, "a person's own choice is kept");
}
