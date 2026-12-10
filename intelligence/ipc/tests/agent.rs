use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use eclipse_gate::risk::GateConfig;
use eclipse_gate::Gate;
use eclipse_intelligenced::provider::ScriptedProvider;
use eclipse_ipc::json;
use eclipse_ipc::{Agent, IpcError};

const T0: u64 = 1_000_000;
const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";

fn agent(replies: &[&str]) -> Agent<ScriptedProvider> {
    Agent::new(
        Gate::new(GateConfig::default()),
        ScriptedProvider::new(replies),
        Box::new(|| T0),
    )
}

fn read_proposal() -> String {
    serde_json::json!({
        "version": 1,
        "id": UUID,
        "action": "fs.read",
        "args": {"path": "/tmp/build.log"},
        "intent": "inspect the build log"
    })
    .to_string()
}

fn install_proposal() -> String {
    serde_json::json!({
        "version": 1,
        "id": UUID,
        "action": "app.install",
        "args": {"source": "apt", "id": "htop"},
        "intent": "install the process viewer"
    })
    .to_string()
}

#[test]
fn submit_encodes_a_routine_read_as_l0() {
    let mut a = agent(&[]);
    let sub = a.submit(&read_proposal()).unwrap();
    let wire: serde_json::Value = serde_json::from_str(&json::submission(&sub)).unwrap();
    assert_eq!(wire["action"], "fs.read");
    assert_eq!(wire["risk"], "L0");
    assert_eq!(wire["decision"], "allow_audited");
    assert!(wire["approval_id"].is_null());
    assert_eq!(a.audit_entries(), 1);
}

#[test]
fn approval_round_trip_issues_a_ticket() {
    let mut a = agent(&[]);
    let sub = a.submit(&install_proposal()).unwrap();
    assert_eq!(sub.risk.as_str(), "L2");
    let approval_id = sub.approval_id.clone().expect("L2 has an approval id");

    let ticket = a.approve(&approval_id).unwrap();
    let wire: serde_json::Value = serde_json::from_str(&json::ticket(&ticket)).unwrap();
    assert_eq!(wire["risk"], "L2");
    assert_eq!(wire["proposal_id"], UUID);
    assert!(!ticket.token.is_empty());
}

#[test]
fn approving_an_unknown_id_is_denied() {
    let mut a = agent(&[]);
    match a.approve("ap-0000000000000000-deadbeef") {
        Err(IpcError::Denied(_)) => {}
        other => panic!("expected denied, got {other:?}"),
    }
}

#[test]
fn execute_fails_closed_until_an_executor_exists() {
    let mut a = agent(&[]);
    match a.execute("any-token") {
        Err(IpcError::Denied(m)) => assert!(m.contains("executor")),
        other => panic!("expected denied, got {other:?}"),
    }
}

#[test]
fn malformed_json_is_malformed_not_executed() {
    let mut a = agent(&[]);
    match a.submit("{not json") {
        Err(IpcError::Malformed(_)) => {}
        other => panic!("expected malformed, got {other:?}"),
    }
    assert_eq!(a.audit_entries(), 0);
}

#[test]
fn turn_returns_message_and_gate_outcomes() {
    let wire = serde_json::json!({
        "message": "Here you go.",
        "proposals": [{
            "version": 1,
            "id": UUID,
            "action": "fs.read",
            "args": {"path": "/tmp/build.log"},
            "intent": "inspect"
        }]
    })
    .to_string();
    let mut a = agent(&[&wire]);
    let out = a.turn("check the log").unwrap();
    let wire: serde_json::Value = serde_json::from_str(&json::turn(&out)).unwrap();
    assert_eq!(wire["message"], "Here you go.");
    assert_eq!(wire["outcomes"][0]["kind"], "allowed");
    assert_eq!(wire["outcomes"][0]["decision"], "allow_audited");
}

#[test]
fn garbage_model_reply_is_a_protocol_error() {
    let mut a = agent(&["not a turn document"]);
    match a.turn("hi") {
        Err(IpcError::Protocol(_)) => {}
        other => panic!("expected protocol error, got {other:?}"),
    }
    assert_eq!(a.audit_entries(), 0);
}

#[test]
fn time_comes_from_the_injected_clock() {
    let now = Arc::new(AtomicU64::new(T0));
    let clock = Arc::clone(&now);
    let mut a = Agent::new(
        Gate::new(GateConfig::default()),
        ScriptedProvider::new(&[]),
        Box::new(move || clock.load(Ordering::Relaxed)),
    );
    let sub = a.submit(&install_proposal()).unwrap();
    let first = sub.expires_at_ms.expect("L2 expires");
    now.fetch_add(1_000, Ordering::Relaxed);
    let second = a.submit(&install_proposal()).unwrap().expires_at_ms.unwrap();
    assert_eq!(second - first, 1_000);
}
