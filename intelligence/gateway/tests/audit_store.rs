use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use eclipse_gate::audit::{AuditEntry, AuditLog, AuditSink};
use eclipse_gate::risk::GateConfig;
use eclipse_gate::{Gate, GateError};

const T0: u64 = 1_000_000;
const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";

fn read_proposal(path: &str) -> String {
    serde_json::json!({
        "version": 1,
        "id": UUID,
        "action": "fs.read",
        "args": {"path": path},
        "intent": "test"
    })
    .to_string()
}

fn temp_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eclipse-gate-audit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let _ = fs::remove_file(&path);
    path
}

#[test]
fn entries_persist_and_reload_verifies() {
    let path = temp_file("persist.jsonl");
    {
        let audit = AuditLog::open_jsonl(&path).unwrap();
        let mut g = Gate::with_audit(GateConfig::default(), audit);
        let sub = g.submit(&read_proposal("/tmp/x"), T0).unwrap();
        g.record_execution(&sub, T0 + 1, "ok").unwrap();
        assert_eq!(g.audit().entries().len(), 2);
    }

    let reloaded = AuditLog::load_jsonl(&path).unwrap();
    assert_eq!(reloaded.entries().len(), 2);
    assert!(reloaded.verify().is_ok());

    // Continuing the log appends after the existing chain.
    let mut g = Gate::with_audit(GateConfig::default(), AuditLog::open_jsonl(&path).unwrap());
    g.submit(&read_proposal("/tmp/y"), T0 + 2).unwrap();
    let final_log = AuditLog::load_jsonl(&path).unwrap();
    assert_eq!(final_log.entries().len(), 3);
    assert_eq!(final_log.entries()[2].prev_hash, final_log.entries()[1].hash);
}

#[test]
fn tampered_file_refuses_to_open() {
    let path = temp_file("tamper.jsonl");
    {
        let mut g = Gate::with_audit(GateConfig::default(), AuditLog::open_jsonl(&path).unwrap());
        g.submit(&read_proposal("/tmp/x"), T0).unwrap();
        g.submit(&read_proposal("/tmp/y"), T0 + 1).unwrap();
    }
    let text = fs::read_to_string(&path).unwrap();
    let tampered = text.replacen("\"risk\":\"L0\"", "\"risk\":\"L3\"", 1);
    fs::write(&path, tampered).unwrap();

    assert!(AuditLog::load_jsonl(&path).is_err());
    assert!(AuditLog::open_jsonl(&path).is_err());
}

#[derive(Debug)]
struct FailingSink;

impl AuditSink for FailingSink {
    fn write(&mut self, _entry: &AuditEntry) -> io::Result<()> {
        Err(io::Error::other("disk full"))
    }
}

#[test]
fn sink_failure_blocks_the_decision() {
    let mut g = Gate::with_audit(GateConfig::default(), AuditLog::with_sink(Box::new(FailingSink)));

    let err = g.submit(&read_proposal("/tmp/x"), T0).unwrap_err();
    assert!(matches!(err, GateError::Audit(m) if m.contains("disk full")));

    // Nothing was recorded and no approval can exist for the failed submission.
    assert!(g.audit().entries().is_empty());
    assert!(matches!(g.approve("ap-0000000000000000-0f8c6e2a-1b2c", T0), Err(GateError::UnknownApproval(_))));
}

#[test]
fn verify_binary_reports_ok_and_detects_tamper() {
    let bin = env!("CARGO_BIN_EXE_eclipse-audit-verify");

    let path = temp_file("bin.jsonl");
    {
        let mut g = Gate::with_audit(GateConfig::default(), AuditLog::open_jsonl(&path).unwrap());
        g.submit(&read_proposal("/tmp/x"), T0).unwrap();
    }
    let ok = Command::new(bin).arg(&path).output().unwrap();
    assert!(ok.status.success());
    assert!(String::from_utf8_lossy(&ok.stdout).starts_with("OK 1 entries"));

    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replacen("\"L0\"", "\"L3\"", 1)).unwrap();
    let bad = Command::new(bin).arg(&path).output().unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("FAIL"));

    let usage = Command::new(bin).output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
}

#[test]
fn reloaded_gate_continues_the_chain_across_restarts() {
    let path = temp_file("restart.jsonl");
    {
        let mut g = Gate::with_audit(GateConfig::default(), AuditLog::open_jsonl(&path).unwrap());
        g.submit(&read_proposal("/tmp/x"), T0).unwrap();
    }
    {
        let mut g = Gate::with_audit(GateConfig::default(), AuditLog::open_jsonl(&path).unwrap());
        g.submit(&read_proposal("/tmp/y"), T0 + 1).unwrap();
    }
    let log = AuditLog::load_jsonl(&path).unwrap();
    assert_eq!(log.entries().len(), 2);
    assert_eq!(log.entries()[1].seq, 1);
    // JsonlSink keeps file append-only; sizes grow monotonically.
    assert!(fs::metadata(&path).unwrap().len() > 0);
}