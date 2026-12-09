//! eclipse-intelligenced — planner session skeleton. Turns a user request into
//! gate decisions. There is deliberately no execute method: the session can
//! only submit proposals to eclipse-gate.

pub mod protocol;
pub mod provider;

use eclipse_gate::risk::RiskClass;
use eclipse_gate::{Decision, Gate, Submission};

pub use provider::{Provider, ProviderError, ScriptedProvider};

#[derive(Debug)]
pub enum SessionError {
    Provider(ProviderError),
    Protocol(protocol::ProtocolError),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::Provider(e) => write!(f, "{e}"),
            SessionError::Protocol(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SessionError {}

#[derive(Debug, Clone)]
pub enum Outcome {
    Allowed {
        proposal_id: String,
        risk: RiskClass,
        decision: Decision,
    },
    NeedsApproval {
        proposal_id: String,
        risk: RiskClass,
        approval_id: String,
        expires_at_ms: u64,
    },
    Denied {
        proposal_id: Option<String>,
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct TurnOutcome {
    pub message: Option<String>,
    pub outcomes: Vec<Outcome>,
}

pub struct Session<P: Provider> {
    pub gate: Gate,
    provider: P,
}

impl<P: Provider> Session<P> {
    pub fn new(gate: Gate, provider: P) -> Self {
        Self { gate, provider }
    }

    /// One conversational turn. Model text is parsed as the wire protocol;
    /// each proposal is submitted to the gate and summarised. Nothing runs.
    pub fn turn(&mut self, user_text: &str, now_ms: u64) -> Result<TurnOutcome, SessionError> {
        let raw = self
            .provider
            .respond(&protocol::render_prompt(user_text))
            .map_err(SessionError::Provider)?;
        let turn = protocol::parse_model_output(&raw).map_err(SessionError::Protocol)?;

        let mut outcomes = Vec::with_capacity(turn.proposals.len());
        for value in &turn.proposals {
            let fallback_id = value.get("id").and_then(|v| v.as_str()).map(str::to_string);
            match self.gate.submit(&value.to_string(), now_ms) {
                Ok(sub) => outcomes.push(classify(sub)),
                Err(e) => outcomes.push(Outcome::Denied {
                    proposal_id: fallback_id,
                    reason: e.to_string(),
                }),
            }
        }
        Ok(TurnOutcome {
            message: turn.message,
            outcomes,
        })
    }
}

fn classify(sub: Submission) -> Outcome {
    match (sub.decision, sub.approval_id, sub.expires_at_ms) {
        (Decision::RequireApproval | Decision::RequireAuth, Some(approval_id), Some(expires_at_ms)) => {
            Outcome::NeedsApproval {
                proposal_id: sub.proposal_id,
                risk: sub.risk,
                approval_id,
                expires_at_ms,
            }
        }
        (decision, _, _) => Outcome::Allowed {
            proposal_id: sub.proposal_id,
            risk: sub.risk,
            decision,
        },
    }
}