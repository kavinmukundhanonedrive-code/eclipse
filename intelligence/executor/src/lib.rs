//! eclipse-executor — orchestration only. It consumes a gate ticket, hands
//! the gate-retained args to a backend, and records what happened. Privilege
//! lives in the backends (polkit-mediated APIs per ADR-0006); this crate has
//! no privileged code and no fallback: an action the backend does not
//! implement is a hard denial.

use eclipse_gate::proposal::Action;
use eclipse_gate::{ExecutionPlan, Gate, GateError, Ticket};
use serde_json::Value;

pub mod files;
pub mod pkg;

pub use files::FileBackend;
pub use pkg::PkgBackend;

#[derive(Debug)]
pub struct BackendError(pub String);

impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "backend error: {}", self.0)
    }
}

impl std::error::Error for BackendError {}

/// The only path from a consumed ticket to a system change. Each real
/// backend (PackageKit, systemd, file broker, ...) implements this and maps
/// every action it does not support to `BackendError`.
pub trait Backend {
    /// Returns an outcome digest (e.g. package version, file hash) for audit.
    fn run(&mut self, action: Action, args: &Value) -> Result<String, BackendError>;
}

#[derive(Debug)]
pub enum ExecError {
    Gate(GateError),
    Backend(String),
}

impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecError::Gate(e) => write!(f, "{e}"),
            ExecError::Backend(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ExecError {}

impl From<GateError> for ExecError {
    fn from(e: GateError) -> Self {
        ExecError::Gate(e)
    }
}

#[derive(Debug, Clone)]
pub struct ExecReport {
    pub ticket: Ticket,
    pub outcome: String,
}

pub struct Executor<B: Backend> {
    gate: Gate,
    backend: B,
}

impl<B: Backend> Executor<B> {
    pub fn new(gate: Gate, backend: B) -> Self {
        Self { gate, backend }
    }

    /// Consumption is the first act; nothing reaches the backend before the
    /// ticket is spent and `ticket.consumed` is durable. A failed action is
    /// recorded as `action.executed` with a `failed:` outcome and reported.
    pub fn execute(&mut self, ticket_token: &str, now_ms: u64) -> Result<ExecReport, ExecError> {
        let plan: ExecutionPlan = self.gate.consume_plan(ticket_token, now_ms)?;
        match self.backend.run(plan.ticket.action, &plan.args) {
            Ok(outcome) => {
                self.gate
                    .record_execution_for(&plan.ticket, now_ms, &format!("ok:{outcome}"))?;
                Ok(ExecReport {
                    ticket: plan.ticket,
                    outcome,
                })
            }
            Err(e) => {
                let _ = self
                    .gate
                    .record_execution_for(&plan.ticket, now_ms, &format!("failed:{e}"));
                Err(ExecError::Backend(e.to_string()))
            }
        }
    }

    pub fn into_gate(self) -> Gate {
        self.gate
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }
}
