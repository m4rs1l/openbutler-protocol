#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Task 1 (sandbox/approval policy axes): the three wire enums, the
//! runtime-view triple, the session stamps, the per-job sandbox, and
//! the policy/rules payloads downstream tasks consume.

use openbutler_protocol::job::{JobRun, JobSandbox};
use openbutler_protocol::payloads::Payload;
use openbutler_protocol::payloads::integrations::{
    RuleDecision, RuleRecord, RulesListAnswer, RulesManagePayload, RuntimeSavePolicyPayload,
    SessionSetPolicyPayload, SetPolicyPayload,
};
use openbutler_protocol::payloads::session::AttachPayload;
use openbutler_protocol::runtime::{
    ApprovalPolicy, ApprovalsReviewer, GranularPolicy, RuntimeViewData, SandboxMode,
};
use serde_json::{Map, Value, json};

fn payload(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

fn sentence<T: Payload>(value: Value) -> String {
    T::parse(&payload(value))
        .err()
        .unwrap_or_else(|| panic!("expected a refusal"))
        .to_string()
}

#[test]
fn sandbox_mode_spellings_roundtrip_and_default() {
    for (mode, wire) in [
        (SandboxMode::ReadOnly, "read-only"),
        (SandboxMode::WorkspaceWrite, "workspace-write"),
        (SandboxMode::DangerFullAccess, "danger-full-access"),
    ] {
        assert_eq!(serde_json::to_value(mode).unwrap(), json!(wire));
        assert_eq!(
            serde_json::from_value::<SandboxMode>(json!(wire)).unwrap(),
            mode
        );
    }
    assert_eq!(SandboxMode::default(), SandboxMode::WorkspaceWrite);
    assert!(serde_json::from_value::<SandboxMode>(json!("volume-write")).is_err());
}

#[test]
fn approval_policy_spellings_roundtrip_and_default() {
    assert_eq!(
        serde_json::to_value(ApprovalPolicy::OnRequest).unwrap(),
        json!("on-request")
    );
    assert_eq!(
        serde_json::to_value(ApprovalPolicy::Never).unwrap(),
        json!("never")
    );
    assert_eq!(
        serde_json::from_value::<ApprovalPolicy>(json!("on-request")).unwrap(),
        ApprovalPolicy::OnRequest
    );
    assert_eq!(ApprovalPolicy::default(), ApprovalPolicy::OnRequest);

    let granular = GranularPolicy {
        sandbox_approval: true,
        rules: false,
        mcp: true,
        request_permissions: false,
        skill_scripts: true,
    };
    let wire = json!({
        "granular": {
            "sandboxApproval": true,
            "rules": false,
            "mcp": true,
            "requestPermissions": false,
            "skillScripts": true
        }
    });
    assert_eq!(
        serde_json::to_value(ApprovalPolicy::Granular(granular)).unwrap(),
        wire
    );
    assert_eq!(
        serde_json::from_value::<ApprovalPolicy>(wire).unwrap(),
        ApprovalPolicy::Granular(granular)
    );
    // A granular payload missing a category is not a policy.
    assert!(
        serde_json::from_value::<ApprovalPolicy>(json!({ "granular": { "rules": true } })).is_err()
    );
    assert!(serde_json::from_value::<ApprovalPolicy>(json!("granular")).is_err());
    assert!(serde_json::from_value::<ApprovalPolicy>(json!("sometimes")).is_err());
}

#[test]
fn granular_policy_default_surfaces_every_category() {
    let granular = GranularPolicy::default();
    assert!(granular.sandbox_approval);
    assert!(granular.rules);
    assert!(granular.mcp);
    assert!(granular.request_permissions);
    assert!(granular.skill_scripts);
}

#[test]
fn approvals_reviewer_spellings_roundtrip_and_default() {
    assert_eq!(
        serde_json::to_value(ApprovalsReviewer::User).unwrap(),
        json!("user")
    );
    assert_eq!(
        serde_json::to_value(ApprovalsReviewer::AutoReview).unwrap(),
        json!("auto-review")
    );
    assert_eq!(
        serde_json::from_value::<ApprovalsReviewer>(json!("auto-review")).unwrap(),
        ApprovalsReviewer::AutoReview
    );
    assert_eq!(ApprovalsReviewer::default(), ApprovalsReviewer::User);
}

#[test]
fn runtime_view_carries_the_triple_instead_of_the_mode() {
    let fixture = include_str!("../conformance/runtime-view.json");
    let runtime: RuntimeViewData = serde_json::from_str(fixture).unwrap();
    assert_eq!(runtime.sandbox_mode, Some(SandboxMode::WorkspaceWrite));
    assert_eq!(runtime.approval_policy, Some(ApprovalPolicy::Never));
    assert_eq!(runtime.approvals_reviewer, Some(ApprovalsReviewer::User));
    let value = serde_json::to_value(&runtime).unwrap();
    assert!(value.get("approvalMode").is_none(), "the old key is gone");
    assert_eq!(value["sandboxMode"], json!("workspace-write"));
    assert_eq!(value["approvalPolicy"], json!("never"));
    assert_eq!(value["approvalsReviewer"], json!("user"));
}

#[test]
fn job_run_without_sandbox_decodes_as_wrap() {
    let old_frame = json!({
        "jobId": "job-1",
        "command": "echo hi",
        "workspaceRoot": "/ws",
        "timeoutSeconds": 30
    });
    let run: JobRun = serde_json::from_value(old_frame).unwrap();
    assert_eq!(run.sandbox, JobSandbox::Wrap);
    assert_eq!(JobSandbox::default(), JobSandbox::Wrap);

    for (sandbox, wire) in [
        (JobSandbox::Wrap, "wrap"),
        (JobSandbox::Plain, "plain"),
        (JobSandbox::ReadOnly, "read-only"),
    ] {
        assert_eq!(serde_json::to_value(sandbox).unwrap(), json!(wire));
        assert_eq!(
            serde_json::from_value::<JobSandbox>(json!(wire)).unwrap(),
            sandbox
        );
    }
    let explicit: JobRun = serde_json::from_value(json!({
        "jobId": "job-2",
        "command": "echo hi",
        "workspaceRoot": "/ws",
        "timeoutSeconds": 30,
        "sandbox": "plain"
    }))
    .unwrap();
    assert_eq!(explicit.sandbox, JobSandbox::Plain);
    let value = serde_json::to_value(&explicit).unwrap();
    assert_eq!(value["sandbox"], json!("plain"));
}

#[test]
fn session_meta_stamps_roundtrip_and_stay_absent_when_unstamped() {
    let fixture = include_str!("../conformance/attach-result.json");
    let value: Value = serde_json::from_str(fixture).unwrap();
    let mut session = value["snapshot"]["session"].clone();
    session.as_object_mut().unwrap().remove("entries");

    let unstamped: openbutler_protocol::session::SessionMeta =
        serde_json::from_value(session.clone()).unwrap();
    assert!(unstamped.sandbox_mode.is_none());
    assert!(unstamped.approval_policy.is_none());
    assert!(unstamped.approvals_reviewer.is_none());
    let wire = serde_json::to_value(&unstamped).unwrap();
    assert!(wire.get("sandboxMode").is_none());
    assert!(wire.get("approvalPolicy").is_none());
    assert!(wire.get("approvalsReviewer").is_none());

    session["sandboxMode"] = json!("danger-full-access");
    session["approvalPolicy"] = json!({
        "granular": {
            "sandboxApproval": false,
            "rules": true,
            "mcp": false,
            "requestPermissions": true,
            "skillScripts": false
        }
    });
    session["approvalsReviewer"] = json!("auto-review");
    let stamped: openbutler_protocol::session::SessionMeta =
        serde_json::from_value(session).unwrap();
    assert_eq!(stamped.sandbox_mode, Some(SandboxMode::DangerFullAccess));
    assert_eq!(
        stamped.approval_policy,
        Some(ApprovalPolicy::Granular(GranularPolicy {
            sandbox_approval: false,
            rules: true,
            mcp: false,
            request_permissions: true,
            skill_scripts: false,
        }))
    );
    assert_eq!(
        stamped.approvals_reviewer,
        Some(ApprovalsReviewer::AutoReview)
    );
    let wire = serde_json::to_value(&stamped).unwrap();
    assert_eq!(wire["sandboxMode"], json!("danger-full-access"));
    assert_eq!(wire["approvalsReviewer"], json!("auto-review"));
}

#[test]
fn policy_writes_accept_any_subset_of_axes() {
    let parsed = SetPolicyPayload::parse(&payload(json!({ "sandboxMode": "read-only" }))).unwrap();
    assert_eq!(parsed.sandbox_mode, Some(SandboxMode::ReadOnly));
    assert_eq!(parsed.approval_policy, None);
    assert_eq!(parsed.approvals_reviewer, None);
    assert_eq!(parsed.review_model, None);

    let parsed = SetPolicyPayload::parse(&payload(json!({
        "approvalPolicy": { "granular": {
            "sandboxApproval": true, "rules": true, "mcp": true,
            "requestPermissions": true, "skillScripts": true } },
        "approvalsReviewer": "auto-review",
        "reviewTimeoutSeconds": 45,
        "approvalTimeoutSeconds": 90,
        "reviewModel": "judge-model"
    })))
    .unwrap();
    assert_eq!(
        parsed.approval_policy,
        Some(ApprovalPolicy::Granular(GranularPolicy::default()))
    );
    assert_eq!(
        parsed.approvals_reviewer,
        Some(ApprovalsReviewer::AutoReview)
    );
    assert_eq!(parsed.review_timeout_seconds, Some(json!(45)));
    assert_eq!(parsed.approval_timeout_seconds, Some(json!(90)));
    assert_eq!(parsed.review_model.as_deref(), Some("judge-model"));

    let parsed = SetPolicyPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.sandbox_mode, None, "an empty subset writes nothing");

    assert_eq!(
        sentence::<SetPolicyPayload>(json!({ "sandboxMode": "volume-write" })),
        "sandboxMode must be read-only, workspace-write, or danger-full-access."
    );
    assert_eq!(
        sentence::<SetPolicyPayload>(json!({ "approvalPolicy": "sometimes" })),
        "approvalPolicy must be on-request, never, or granular."
    );
    assert_eq!(
        sentence::<SetPolicyPayload>(json!({ "approvalsReviewer": "robot" })),
        "approvalsReviewer must be user or auto-review."
    );
}

#[test]
fn runtime_and_session_policy_writes_carry_optional_axes() {
    let parsed = RuntimeSavePolicyPayload::parse(&payload(json!({
        "approvalPolicy": "never"
    })))
    .unwrap();
    assert_eq!(parsed.approval_policy, Some(ApprovalPolicy::Never));
    assert_eq!(parsed.sandbox_mode, None);

    let parsed = SessionSetPolicyPayload::parse(&payload(json!({
        "sessionId": "ses-1",
        "sandboxMode": "danger-full-access",
        "approvalsReviewer": "auto-review"
    })))
    .unwrap();
    assert_eq!(parsed.session_id.as_deref(), Some("ses-1"));
    assert_eq!(parsed.sandbox_mode, Some(SandboxMode::DangerFullAccess));
    assert_eq!(parsed.approval_policy, None);
    assert_eq!(
        parsed.approvals_reviewer,
        Some(ApprovalsReviewer::AutoReview)
    );

    // An unnamed session stamp addresses the attached session.
    let parsed = SessionSetPolicyPayload::parse(&payload(json!({
        "sandboxMode": "read-only"
    })))
    .unwrap();
    assert_eq!(parsed.session_id, None);

    assert_eq!(
        sentence::<SessionSetPolicyPayload>(json!({ "sessionId": 42 })),
        "sessionId must be a non-empty string under 64 bytes."
    );
    assert_eq!(
        sentence::<RuntimeSavePolicyPayload>(json!({ "sandboxMode": "open" })),
        "sandboxMode must be read-only, workspace-write, or danger-full-access."
    );
}

#[test]
fn rules_manage_validates_command_and_per_command_shapes() {
    let parsed = RulesManagePayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(parsed.command, None, "absent means list, like mcp.manage");

    let parsed = RulesManagePayload::parse(&payload(json!({
        "command": "add",
        "pattern": [["git"], ["status", "log"]],
        "decision": "prompt",
        "justification": "check first"
    })))
    .unwrap();
    assert_eq!(parsed.command.as_deref(), Some("add"));
    assert_eq!(
        parsed.pattern,
        Some(vec![
            vec!["git".to_owned()],
            vec!["status".to_owned(), "log".to_owned()]
        ])
    );
    assert_eq!(parsed.decision, Some(RuleDecision::Prompt));
    assert_eq!(parsed.justification.as_deref(), Some("check first"));

    let parsed = RulesManagePayload::parse(&payload(json!({
        "command": "remove", "ruleId": "rul-1", "account": "alice"
    })))
    .unwrap();
    assert_eq!(parsed.rule_id.as_deref(), Some("rul-1"));
    assert_eq!(parsed.account.as_deref(), Some("alice"));

    assert_eq!(
        sentence::<RulesManagePayload>(json!({ "command": "wipe" })),
        "rules.manage action must be add, list, or remove."
    );
    assert_eq!(
        sentence::<RulesManagePayload>(json!({ "command": "add", "decision": "allow" })),
        "pattern must be a non-empty list of token alternatives."
    );
    assert_eq!(
        sentence::<RulesManagePayload>(json!({
            "command": "add", "pattern": [["git"]]
        })),
        "decision must be allow, prompt, or forbidden."
    );
    assert_eq!(
        sentence::<RulesManagePayload>(json!({
            "command": "add", "pattern": [[]], "decision": "allow"
        })),
        "pattern must be a non-empty list of token alternatives."
    );
    assert_eq!(
        sentence::<RulesManagePayload>(json!({ "command": "remove" })),
        "ruleId must be a non-empty string under 64 bytes."
    );
}

#[test]
fn rules_answers_roundtrip_the_record_shape() {
    assert_eq!(
        serde_json::to_value(RuleDecision::Allow).unwrap(),
        json!("allow")
    );
    assert_eq!(
        serde_json::to_value(RuleDecision::Prompt).unwrap(),
        json!("prompt")
    );
    assert_eq!(
        serde_json::to_value(RuleDecision::Forbidden).unwrap(),
        json!("forbidden")
    );

    let answer = RulesListAnswer {
        rules: vec![RuleRecord {
            id: "rul-1".to_owned(),
            pattern: vec![vec!["rm".to_owned()], vec!["-rf".to_owned()]],
            decision: RuleDecision::Forbidden,
            justification: "never recursive-delete".to_owned(),
            account: None,
        }],
    };
    let value = serde_json::to_value(&answer).unwrap();
    assert_eq!(value["rules"][0]["id"], json!("rul-1"));
    assert_eq!(value["rules"][0]["pattern"], json!([["rm"], ["-rf"]]));
    assert_eq!(value["rules"][0]["decision"], json!("forbidden"));
    assert_eq!(
        value["rules"][0]["justification"],
        json!("never recursive-delete")
    );
    assert!(value["rules"][0].get("account").is_none());
    let back: RulesListAnswer = serde_json::from_value(value).unwrap();
    assert_eq!(back, answer);
}

#[test]
fn policy_actions_are_catalogued_with_their_authority() {
    let settings = openbutler_protocol::find("settings.set-policy").unwrap();
    assert_eq!(
        settings.capability,
        openbutler_protocol::Capability::SettingsManage
    );
    assert!(settings.mutates && !settings.view_only);

    let runtime = openbutler_protocol::find("runtime.save-policy").unwrap();
    assert_eq!(
        runtime.capability,
        openbutler_protocol::Capability::SessionsWrite
    );

    let session = openbutler_protocol::find("session.set-policy").unwrap();
    assert_eq!(
        session.capability,
        openbutler_protocol::Capability::SessionsWrite
    );

    let rules = openbutler_protocol::find("rules.manage").unwrap();
    assert_eq!(rules.capability, openbutler_protocol::Capability::Identity);
    let commands = rules.commands.expect("rules.manage publishes subcommands");
    assert_eq!(commands.len(), 3);
    assert_eq!(commands[0].name, "list");
    assert!(!commands[0].mutates);
    assert_eq!(commands[1].name, "add");
    assert!(commands[1].mutates);
    assert_eq!(commands[2].name, "remove");
    assert!(commands[2].mutates);
}

#[test]
fn attach_carries_policy_axes_and_refuses_bad_spellings() {
    let parsed = AttachPayload::parse(&payload(json!({
        "sandboxMode": "read-only",
        "approvalPolicy": {"granular": {
            "sandboxApproval": false,
            "rules": true,
            "mcp": false,
            "requestPermissions": true,
            "skillScripts": true
        }},
        "approvalsReviewer": "auto-review"
    })))
    .unwrap();
    assert_eq!(parsed.sandbox_mode, Some(SandboxMode::ReadOnly));
    assert_eq!(
        parsed.approval_policy,
        Some(ApprovalPolicy::Granular(GranularPolicy {
            sandbox_approval: false,
            rules: true,
            mcp: false,
            request_permissions: true,
            skill_scripts: true,
        }))
    );
    assert_eq!(
        parsed.approvals_reviewer,
        Some(ApprovalsReviewer::AutoReview)
    );

    let absent = AttachPayload::parse(&payload(json!({}))).unwrap();
    assert_eq!(absent.sandbox_mode, None);
    assert_eq!(absent.approval_policy, None);
    assert_eq!(absent.approvals_reviewer, None);

    assert_eq!(
        sentence::<AttachPayload>(json!({ "sandboxMode": "open" })),
        "sandboxMode must be read-only, workspace-write, or danger-full-access."
    );
}
