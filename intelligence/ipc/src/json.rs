//! Wire encoding for the D-Bus surfaces. Every payload is a JSON string; the
//! model never sees tickets, so ticket JSON is only produced for Approve.

use eclipse_gate::{Submission, Ticket};
use eclipse_intelligenced::{Outcome, TurnOutcome};
use serde_json::{json, Value};

pub fn submission(s: &Submission) -> String {
    json!({
        "proposal_id": s.proposal_id,
        "action": s.action.as_str(),
        "risk": s.risk.as_str(),
        "decision": s.decision.as_str(),
        "proposal_hash": s.proposal_hash,
        "approval_id": s.approval_id,
        "expires_at_ms": s.expires_at_ms,
    })
    .to_string()
}

pub fn ticket(t: &Ticket) -> String {
    json!({
        "token": t.token,
        "proposal_id": t.proposal_id,
        "action": t.action.as_str(),
        "risk": t.risk.as_str(),
        "proposal_hash": t.proposal_hash,
        "expires_at_ms": t.expires_at_ms,
    })
    .to_string()
}

pub fn turn(t: &TurnOutcome) -> String {
    let outcomes: Vec<Value> = t
        .outcomes
        .iter()
        .map(|o| match o {
            Outcome::Allowed {
                proposal_id,
                risk,
                decision,
            } => json!({
                "kind": "allowed",
                "proposal_id": proposal_id,
                "risk": risk.as_str(),
                "decision": decision.as_str(),
            }),
            Outcome::NeedsApproval {
                proposal_id,
                risk,
                approval_id,
                expires_at_ms,
            } => json!({
                "kind": "needs_approval",
                "proposal_id": proposal_id,
                "risk": risk.as_str(),
                "approval_id": approval_id,
                "expires_at_ms": expires_at_ms,
            }),
            Outcome::Denied {
                proposal_id,
                reason,
            } => json!({
                "kind": "denied",
                "proposal_id": proposal_id,
                "reason": reason,
            }),
        })
        .collect();
    json!({"message": t.message, "outcomes": outcomes}).to_string()
}
