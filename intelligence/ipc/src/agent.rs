//! Core logic of the session agent: proposals in, gate decisions out.

use eclipse_gate::{Gate, GateError, Submission, Ticket};
use eclipse_intelligenced::{Provider, ProviderError, Session, SessionError, TurnOutcome};

pub type NowFn = Box<dyn Fn() -> u64 + Send + Sync>;

/// Object-safe wrapper so the bus layer can hold one concrete agent type.
pub struct DynProvider(pub Box<dyn Provider + Send>);

impl Provider for DynProvider {
    fn respond(&mut self, prompt: &str) -> Result<String, ProviderError> {
        self.0.respond(prompt)
    }
}

#[derive(Debug)]
pub enum IpcError {
    Malformed(String),
    Expired,
    Denied(String),
    Audit(String),
    Provider(String),
    Protocol(String),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::Malformed(m) => write!(f, "malformed: {m}"),
            IpcError::Expired => write!(f, "expired"),
            IpcError::Denied(m) => write!(f, "denied: {m}"),
            IpcError::Audit(m) => write!(f, "audit: {m}"),
            IpcError::Provider(m) => write!(f, "provider: {m}"),
            IpcError::Protocol(m) => write!(f, "protocol: {m}"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<GateError> for IpcError {
    fn from(e: GateError) -> Self {
        let msg = e.to_string();
        match e {
            GateError::Malformed(m) => IpcError::Malformed(m),
            GateError::Expired => IpcError::Expired,
            GateError::UnknownApproval(_) | GateError::ReusedTicket => IpcError::Denied(msg),
            GateError::Audit(m) => IpcError::Audit(m),
        }
    }
}

impl From<SessionError> for IpcError {
    fn from(e: SessionError) -> Self {
        match e {
            SessionError::Provider(p) => IpcError::Provider(p.to_string()),
            SessionError::Protocol(p) => IpcError::Protocol(p.to_string()),
        }
    }
}

pub struct Agent<P: Provider> {
    session: Session<P>,
    now: NowFn,
}

impl<P: Provider> Agent<P> {
    pub fn new(gate: Gate, provider: P, now: NowFn) -> Self {
        Self {
            session: Session::new(gate, provider),
            now,
        }
    }

    pub fn submit(&mut self, proposal_json: &str) -> Result<Submission, IpcError> {
        Ok(self.session.gate.submit(proposal_json, (self.now)())?)
    }

    pub fn approve(&mut self, approval_id: &str) -> Result<Ticket, IpcError> {
        Ok(self.session.gate.approve(approval_id, (self.now)())?)
    }

    /// No privileged executor exists yet; nothing is consumed, nothing runs.
    pub fn execute(&mut self, _ticket: &str) -> Result<(), IpcError> {
        Err(IpcError::Denied(
            "privileged executor not installed".into(),
        ))
    }

    pub fn turn(&mut self, user_text: &str) -> Result<TurnOutcome, IpcError> {
        Ok(self.session.turn(user_text, (self.now)())?)
    }

    pub fn audit_entries(&self) -> usize {
        self.session.gate.audit().entries().len()
    }
}
