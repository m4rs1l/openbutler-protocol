#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The action catalog's own contract: name shape, uniqueness, the frame steps
//! that are not actions, and the exposure boundary that decides which calls
//! need the host machine's identity.

use std::collections::BTreeSet;

use openbutler_protocol::{ACTIONS, Exposure, find, is_known};

#[test]
fn every_action_name_is_well_formed() {
    for action in ACTIONS {
        let name = action.name;
        assert!(
            (1..=64).contains(&name.len()),
            "{name} must be 1-64 bytes (a frame header budget)"
        );
        assert!(
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'),
            "{name} must be ascii letters, digits, dots, underscores or hyphens"
        );
        assert!(
            !name.starts_with('.') && !name.ends_with('.') && !name.contains(".."),
            "{name} must not have an empty segment"
        );
        assert!(
            name.chars().next().is_some_and(|c| c.is_ascii_lowercase()),
            "{name} must start with a letter"
        );
    }
}

#[test]
fn no_two_actions_share_a_name() {
    let mut seen = BTreeSet::new();
    for action in ACTIONS {
        assert!(
            seen.insert(action.name),
            "{} is catalogued twice",
            action.name
        );
    }
}

#[test]
fn find_answers_the_catalogued_entry_and_nothing_else() {
    let search = find("session.search").expect("session.search is catalogued");
    assert_eq!(search.exposure, Exposure::Remote);
    assert!(!search.mutates, "a search never changes stored state");
    assert!(search.view_only, "a search is safe on a read-only view");

    assert!(find("session.nope").is_none());
    assert!(find("").is_none());
    assert!(!is_known("Session.Search"), "names are case-sensitive");
}

#[test]
fn admission_steps_are_not_actions() {
    // login/auth/pair are decided before any action is read; cataloguing them
    // would let a client believe they run through the dispatcher.
    for step in ["login", "auth", "pair", "attach.first-frame"] {
        assert!(!is_known(step), "{step} is admission, not an action");
    }
}

#[test]
fn the_catalog_serves_every_domain_the_host_exposes() {
    for name in [
        "status",
        "session.list",
        "session.search",
        "session.send",
        "settings.setup",
        "catalog.listModels",
        "permissions.set-mode",
        "schedule.manage",
        "ledger.events",
        "usage.report",
        "skills.list",
        "mcp.manage",
        "about.report",
    ] {
        assert!(is_known(name), "{name} must be catalogued");
    }
}

#[test]
fn only_the_calls_that_need_the_machine_are_local() {
    // The exact set, so a silent flip in either direction fails here: opening
    // one of these to a remote session hands it the host's own authority.
    let local: BTreeSet<&str> = ACTIONS
        .iter()
        .filter(|action| action.exposure == Exposure::Local)
        .map(|action| action.name)
        .collect();
    let expected: BTreeSet<&str> = [
        "admin.create",
        "logs.tail",
        "sessions.prune",
        "settings.set-listen",
        "stop",
        "web.report",
    ]
    .into_iter()
    .collect();
    assert_eq!(local, expected);

    for name in [
        "session.search",
        "session.send",
        "keys.add",
        "settings.setup",
    ] {
        let action = find(name).unwrap();
        assert_eq!(
            action.exposure,
            Exposure::Remote,
            "{name} is for a signed-in session"
        );
    }
}

#[test]
fn only_attach_opens_a_live_stream() {
    // The browser bridge can serve any action whose answer is one envelope;
    // a streaming action needs the IPC connection, so the catalog names it and
    // the bridge refuses it by that fact rather than by a hard-coded name.
    let streaming: Vec<&str> = ACTIONS
        .iter()
        .filter(|action| action.streams)
        .map(|action| action.name)
        .collect();
    assert_eq!(streaming, vec!["attach"]);
    assert!(!find("session.list").unwrap().streams);
}

#[test]
fn an_entry_renders_as_the_reference_shape() {
    let action = find("admin.create").unwrap();
    let json = action.to_json();
    assert_eq!(json["name"], "admin.create");
    assert_eq!(json["exposure"], "local");
    assert_eq!(json["mutates"], true);
    assert_eq!(json["viewOnly"], false);
    assert_eq!(json["streams"], false);
    assert_eq!(
        find("attach").unwrap().to_json()["streams"],
        true,
        "a live session streams"
    );
    assert_eq!(
        Exposure::Remote.as_str(),
        "remote",
        "the wire spelling is part of the reference"
    );
}
