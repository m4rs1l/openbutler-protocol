#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The action catalog's own contract: name shape, uniqueness, the frame steps
//! that are not actions, and the exposure boundary that decides which calls
//! need the host machine's identity.

use std::collections::BTreeSet;

use openbutler_protocol::Exposure::{Local, Remote};
use openbutler_protocol::{ACTIONS, Action, Capability, CommandExposure, Exposure, find, is_known};
use serde_json::json;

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
    for step in ["hello", "login", "auth", "pair", "attach.first-frame"] {
        assert!(!is_known(step), "{step} is admission, not an action");
    }
}

#[test]
fn the_catalog_serves_every_domain_the_host_exposes() {
    for name in [
        "status",
        "whoami",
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
        "admin.backup-delete",
        "admin.backup-restore",
        "daemon.enable",
        "daemon.disable",
        "logs.tail",
        "sessions.prune",
        "settings.set-listen",
        "settings.set-trusted-paths",
        "sandbox",
    ]
    .into_iter()
    .collect();
    assert_eq!(local, expected);

    for name in [
        "session.search",
        "session.send",
        "keys.add",
        "settings.setup",
        "settings.set-backup-schedule",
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
fn agent_computer_action_is_remote_settings_manage() {
    // The agent computer is an account-plane admin operation, not host
    // machine config: a signed-in remote admin may call it, unlike
    // settings.set-listen which stays Local.
    let action = find("settings.set-agent-computer").unwrap();
    assert_eq!(action.exposure, Exposure::Remote);
    assert_eq!(action.capability, Capability::SettingsManage);
    assert!(action.mutates);
    assert!(!action.view_only);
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
fn every_action_declares_a_capability() {
    // The contract at full detail: 71 actions, 11 keys, exact mapping. A
    // capability reassignment is a permission change, so it must fail here
    // rather than land inside an unrelated refactor.
    let expected: &[(&str, Capability)] = &[
        ("status", Capability::StatusRead),
        ("whoami", Capability::Identity),
        ("workspace.acknowledge-root", Capability::Identity),
        ("stop", Capability::HostManage),
        ("auth.logout", Capability::Identity),
        ("device.list", Capability::Identity),
        ("device.revoke", Capability::Identity),
        ("executor.origins", Capability::Identity),
        ("about.report", Capability::StatusRead),
        ("config.report", Capability::StatusRead),
        ("settings.reload", Capability::SettingsManage),
        ("settings.setup", Capability::SettingsManage),
        ("settings.setup.review", Capability::SettingsManage),
        ("settings.models", Capability::SettingsManage),
        ("settings.set-listen", Capability::SettingsManage),
        ("settings.set-agent-computer", Capability::SettingsManage),
        ("settings.set-backup-schedule", Capability::SettingsManage),
        ("settings.set-trusted-paths", Capability::SettingsManage),
        ("admin.backup", Capability::HostManage),
        ("admin.backup-list", Capability::HostManage),
        ("admin.backup-delete", Capability::HostManage),
        ("admin.backup-restore", Capability::HostManage),
        ("user.list", Capability::UsersManage),
        ("user.add", Capability::UsersManage),
        ("user.remove", Capability::UsersManage),
        ("user.disable", Capability::UsersManage),
        ("user.enable", Capability::UsersManage),
        ("user.passwd", Capability::Identity),
        ("keys.list", Capability::KeysManage),
        ("keys.add", Capability::KeysManage),
        ("keys.remove", Capability::KeysManage),
        ("permissions.set-mode", Capability::SettingsManage),
        ("permissions.manage", Capability::SettingsManage),
        ("catalog.listProviders", Capability::CatalogRead),
        ("catalog.listModels", Capability::CatalogRead),
        ("catalog.listToolModels", Capability::CatalogRead),
        ("attach", Capability::SessionsRead),
        ("session.list", Capability::SessionsRead),
        ("session.search", Capability::SessionsRead),
        ("session.load", Capability::SessionsRead),
        ("session.entries-range", Capability::SessionsRead),
        ("session.find-attachment", Capability::SessionsRead),
        ("session.new", Capability::SessionsWrite),
        ("session.select-model", Capability::SessionsWrite),
        ("session.flush", Capability::SessionsWrite),
        ("session.add-entry", Capability::SessionsWrite),
        ("session.send", Capability::SessionsWrite),
        ("session.approve", Capability::SessionsWrite),
        ("session.stop", Capability::SessionsWrite),
        ("session.compact", Capability::SessionsWrite),
        ("session.queue", Capability::SessionsWrite),
        ("session.answer", Capability::SessionsWrite),
        ("session.command", Capability::SessionsWrite),
        ("runtime.save-reasoning", Capability::SessionsWrite),
        ("runtime.save-show-reasoning", Capability::SessionsWrite),
        ("runtime.save-approval-mode", Capability::SessionsWrite),
        ("runtime.save-policy", Capability::SessionsWrite),
        ("session.set-policy", Capability::SessionsWrite),
        ("auto_review.approve", Capability::SessionsWrite),
        ("ledger.events", Capability::LogsRead),
        ("ledger.actions", Capability::LogsRead),
        ("ledger.prune", Capability::HostManage),
        ("events.retry", Capability::HostManage),
        ("usage.report", Capability::StatusRead),
        ("skills.list", Capability::CatalogRead),
        ("mcp.manage", Capability::McpManage),
        ("oauth.begin", Capability::McpManage),
        ("oauth.complete", Capability::McpManage),
        ("sandbox.network", Capability::Identity),
        ("rules.manage", Capability::Identity),
        ("schedule.manage", Capability::SettingsManage),
        ("logs.tail", Capability::LogsRead),
        ("logs.query", Capability::LogsRead),
        ("logs.set-level", Capability::SettingsManage),
        ("settings.set-update", Capability::SettingsManage),
        ("settings.set-policy", Capability::SettingsManage),
        ("audit.query", Capability::LogsRead),
        ("notifications.emit", Capability::Notifications),
        ("notifications.list", Capability::Notifications),
        ("notifications.mark-read", Capability::Notifications),
        ("sessions.prune", Capability::HostManage),
        ("daemon.enable", Capability::HostManage),
        ("daemon.disable", Capability::HostManage),
        ("daemon.update", Capability::HostManage),
        ("sandbox", Capability::HostManage),
    ];
    assert_eq!(
        expected.len(),
        ACTIONS.len(),
        "the pin covers the whole catalog: add the new action's row"
    );
    for (name, capability) in expected {
        let action = find(name).unwrap_or_else(|| panic!("{name} is catalogued"));
        assert_eq!(
            action.capability, *capability,
            "{name} must require {capability:?}"
        );
    }

    // The key spellings themselves are part of the wire and of role data.
    let spellings: BTreeSet<&str> = Capability::ALL
        .iter()
        .copied()
        .map(Capability::as_str)
        .collect();
    assert_eq!(
        spellings,
        [
            "sessions.write",
            "sessions.read",
            "sessions.any",
            "settings.manage",
            "host.manage",
            "users.manage",
            "keys.manage",
            "mcp.manage",
            "logs.read",
            "catalog.read",
            "status.read",
            "notifications",
            "self",
        ]
        .into_iter()
        .collect::<BTreeSet<&str>>()
    );
    assert_eq!(
        spellings.len(),
        Capability::ALL.len(),
        "key spellings must be unique"
    );
}

/// The machine identity's set is a strict subset of the declared keys
/// and carries no account surface: agent work belongs to a signed-in
/// account, while the local admin keeps the whole maintenance and
/// bootstrap surface.
#[test]
fn machine_admin_is_a_strict_subset_without_the_account_surface() {
    let machine = Capability::MACHINE_ADMIN;
    for key in machine {
        assert!(
            Capability::ALL.contains(key),
            "{key:?} must be a declared key"
        );
    }
    assert!(
        machine.len() < Capability::ALL.len(),
        "the account surface is not the machine's"
    );
    for key in [
        Capability::SessionsWrite,
        Capability::SessionsRead,
        Capability::SessionsAny,
        Capability::Notifications,
    ] {
        assert!(!machine.contains(&key), "{key:?} needs a signed-in account");
    }
    for key in [
        Capability::HostManage,
        Capability::UsersManage,
        Capability::SettingsManage,
        Capability::KeysManage,
        Capability::StatusRead,
        Capability::LogsRead,
        Capability::CatalogRead,
        Capability::Identity,
    ] {
        assert!(machine.contains(&key), "{key:?} is local admin work");
    }
}

#[test]
fn an_entry_renders_as_the_reference_shape() {
    let action = find("daemon.enable").unwrap();
    let json = action.to_json();
    assert_eq!(json["name"], "daemon.enable");
    assert_eq!(json["exposure"], "local");
    assert_eq!(json["mutates"], true);
    assert_eq!(json["viewOnly"], false);
    assert_eq!(json["capability"], "host.manage");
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

#[test]
fn entries_without_subcommands_keep_their_exact_json_shape() {
    let expected = |name: &str,
                    exposure: &str,
                    mutates: bool,
                    view_only: bool,
                    capability: &str,
                    streams: bool| {
        json!({
            "name": name,
            "exposure": exposure,
            "mutates": mutates,
            "viewOnly": view_only,
            "capability": capability,
            "streams": streams,
        })
    };

    assert_eq!(
        Action::new("legacy", Remote, false, true, Capability::StatusRead).to_json(),
        expected("legacy", "remote", false, true, "status.read", false)
    );
    assert_eq!(
        find("daemon.enable").unwrap().to_json()["capability"],
        "host.manage"
    );
    assert_eq!(
        find("attach").unwrap().to_json(),
        expected("attach", "remote", false, false, "sessions.read", true)
    );
    for action in ACTIONS {
        if action.commands.is_none() {
            let rendered = action.to_json();
            assert_eq!(
                rendered,
                expected(
                    action.name,
                    action.exposure.as_str(),
                    action.mutates,
                    action.view_only,
                    action.capability.as_str(),
                    action.streams,
                ),
                "{} must not gain fields",
                action.name
            );
        }
    }
}

#[test]
fn mcp_manage_publishes_each_commands_authority() {
    let rendered = find("mcp.manage").unwrap().to_json();
    assert_eq!(
        rendered["commands"],
        json!({
            "list": { "exposure": "remote", "mutates": false },
            "add": { "exposure": "remote", "mutates": true },
            "remove": { "exposure": "remote", "mutates": true },
        })
    );
    assert_eq!(rendered["name"], "mcp.manage");
    assert_eq!(rendered["exposure"], "remote");
    assert_eq!(rendered["mutates"], true);
    assert_eq!(rendered["viewOnly"], false);
    assert_eq!(rendered["streams"], false);
}

#[test]
fn schedule_manage_publishes_its_read_and_mutating_commands() {
    assert_eq!(
        find("schedule.manage").unwrap().to_json()["commands"],
        json!({
            "capabilities": { "exposure": "remote", "mutates": false },
            "list": { "exposure": "remote", "mutates": false },
            "log": { "exposure": "remote", "mutates": false },
            "run": { "exposure": "remote", "mutates": true },
            "add": { "exposure": "remote", "mutates": true },
            "update": { "exposure": "remote", "mutates": true },
            "remove": { "exposure": "remote", "mutates": true },
            "enable": { "exposure": "remote", "mutates": true },
            "disable": { "exposure": "remote", "mutates": true },
        })
    );
}

#[test]
fn notifications_actions_carry_their_authority() {
    let emit = find("notifications.emit").expect("notifications.emit is catalogued");
    assert_eq!(emit.exposure, Remote, "any signed-in client may notify");
    assert!(emit.mutates, "it writes the inbox");
    assert!(
        !emit.view_only,
        "a view-only session must not push notifications"
    );

    let list = find("notifications.list").expect("notifications.list is catalogued");
    assert_eq!(list.exposure, Remote);
    assert!(!list.mutates, "reading the inbox changes nothing");
    assert!(list.view_only, "a read-only session may read the inbox");

    let read = find("notifications.mark-read").expect("notifications.mark-read is catalogued");
    assert_eq!(read.exposure, Remote);
    assert!(read.mutates, "it writes read_at");
    assert!(!read.view_only, "marking read is a write");
}

#[test]
fn reporting_actions_are_view_only_and_writes_are_not() {
    // The view_only flag answers one question for every action: may a
    // read-only session call it? Reads say yes, writes never do - the
    // gate consults this flag for pre-attach actions too, so a flag that
    // lied there would escalate a view-only session into host state.
    for name in [
        "status",
        "whoami",
        "about.report",
        "config.report",
        "usage.report",
        "keys.list",
        "session.list",
        "logs.query",
        "audit.query",
        "notifications.list",
    ] {
        let action = find(name).expect(name);
        assert!(action.view_only, "{name} is a read and must be view-only");
    }
    for name in [
        "settings.setup",
        "settings.reload",
        "keys.add",
        "logs.set-level",
        "notifications.emit",
        "notifications.mark-read",
        "stop",
    ] {
        let action = find(name).expect(name);
        assert!(!action.view_only, "{name} writes and must not be view-only");
    }
}

#[test]
fn only_real_subcommand_differences_are_published() {
    let with_commands: Vec<&str> = ACTIONS
        .iter()
        .filter(|action| action.commands.is_some())
        .map(|action| action.name)
        .collect();
    assert_eq!(
        with_commands,
        vec!["mcp.manage", "rules.manage", "schedule.manage"]
    );

    for action in ACTIONS {
        let Some(commands) = action.commands else {
            continue;
        };
        let mut names = BTreeSet::new();
        let mut authorities = BTreeSet::new();
        for command in commands {
            assert!(
                names.insert(command.name),
                "{} repeats {}",
                action.name,
                command.name
            );
            authorities.insert((command.exposure.as_str(), command.mutates));
        }
        assert!(
            authorities.len() > 1,
            "{} has no per-command difference",
            action.name
        );
    }
}

#[test]
fn command_metadata_is_opt_in_and_keeps_action_fields() {
    const COMMANDS: &[CommandExposure] = &[
        CommandExposure::new("read", Remote, false),
        CommandExposure::new("write", Local, true),
    ];
    let rendered = Action::new("example", Remote, true, false, Capability::SettingsManage)
        .with_commands(COMMANDS)
        .to_json();
    let mut expected = json!({
        "name": "example",
        "exposure": "remote",
        "mutates": true,
        "viewOnly": false,
        "capability": "settings.manage",
        "streams": false,
    });
    expected["commands"] = json!({
        "read": { "exposure": "remote", "mutates": false },
        "write": { "exposure": "local", "mutates": true },
    });
    assert_eq!(rendered, expected);
}
