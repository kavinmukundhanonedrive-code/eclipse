use eclipse_executor::{Backend, BackendError, ExecError, Executor};
use eclipse_gate::proposal::Action;
use eclipse_gate::risk::GateConfig;
use eclipse_gate::{Gate, GateError};
use serde_json::{json, Value};

const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";
const T0: u64 = 1_000_000;

fn proposal(action: &str, args: Value) -> String {
    json!({
        "version": 1,
        "id": UUID,
        "action": action,
        "args": args,
        "intent": "test"
    })
    .to_string()
}

fn install() -> String {
    proposal("app.install", json!({"source": "apt", "id": "htop"}))
}

fn approved(g: &mut Gate, body: &str, now: u64) -> String {
    let s = g.submit(body, now).unwrap();
    g.approve(s.approval_id.as_ref().unwrap(), now + 1)
        .unwrap()
        .token
}

#[derive(Default)]
struct Recorder {
    calls: Vec<(Action, Value)>,
    fail: bool,
}

impl Backend for Recorder {
    fn run(&mut self, action: Action, args: &Value) -> Result<String, BackendError> {
        self.calls.push((action, args.clone()));
        if self.fail {
            Err(BackendError("simulated backend failure".into()))
        } else {
            Ok(format!("digest:{}", action.as_str()))
        }
    }
}

#[test]
fn execute_consumes_once_dispatches_and_audits() {
    let mut g = Gate::new(GateConfig::default());
    let token = approved(&mut g, &install(), T0);
    let mut ex = Executor::new(g, Recorder::default());

    let report = ex.execute(&token, T0 + 2000).unwrap();
    assert_eq!(report.ticket.action, Action::AppInstall);
    assert_eq!(report.outcome, "digest:app.install");

    let calls = &ex.backend().calls;
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, Action::AppInstall);
    assert_eq!(calls[0].1, json!({"source": "apt", "id": "htop"}));

    assert!(matches!(
        ex.execute(&token, T0 + 3000),
        Err(ExecError::Gate(GateError::ReusedTicket))
    ));

    let gate = ex.into_gate();
    let executed: Vec<_> = gate
        .audit()
        .entries()
        .iter()
        .filter(|e| e.kind == "action.executed")
        .collect();
    assert_eq!(executed.len(), 1);
    assert_eq!(executed[0].detail, "ok:digest:app.install");
    assert!(gate.audit().verify().is_ok());
}

#[test]
fn backend_failure_is_recorded_and_reported() {
    let mut g = Gate::new(GateConfig::default());
    let token = approved(&mut g, &install(), T0);
    let mut ex = Executor::new(g, Recorder { fail: true, ..Default::default() });

    assert!(matches!(
        ex.execute(&token, T0 + 2000),
        Err(ExecError::Backend(_))
    ));
    // consumed even on failure: retrying is a new proposal, never a retry
    assert!(matches!(
        ex.execute(&token, T0 + 3000),
        Err(ExecError::Gate(GateError::ReusedTicket))
    ));

    let gate = ex.into_gate();
    let executed: Vec<_> = gate
        .audit()
        .entries()
        .iter()
        .filter(|e| e.kind == "action.executed")
        .collect();
    assert_eq!(executed.len(), 1);
    assert!(executed[0].detail.starts_with("failed:"));
    assert!(gate.audit().verify().is_ok());
}

#[test]
fn expired_ticket_never_reaches_the_backend() {
    let mut g = Gate::new(GateConfig::default());
    let body = json!({
        "version": 1,
        "id": UUID,
        "action": "shell.exec",
        "args": {"profile": "build-tools", "argv": ["cargo", "build"]},
        "intent": "test",
        "expires_in_s": 5
    })
    .to_string();
    let s = g.submit(&body, T0).unwrap();
    let ticket = g.approve(s.approval_id.as_ref().unwrap(), T0 + 1).unwrap();

    let mut ex = Executor::new(g, Recorder::default());
    assert!(matches!(
        ex.execute(&ticket.token, ticket.expires_at_ms + 1),
        Err(ExecError::Gate(GateError::Expired))
    ));
    assert!(ex.backend().calls.is_empty());
    assert!(ex.into_gate().audit().verify().is_ok());
}

#[test]
fn unknown_ticket_is_denied_without_dispatch() {
    let mut ex = Executor::new(Gate::new(GateConfig::default()), Recorder::default());
    assert!(matches!(
        ex.execute("deadbeef", T0),
        Err(ExecError::Gate(GateError::UnknownApproval(_)))
    ));
    assert!(ex.backend().calls.is_empty());
}
