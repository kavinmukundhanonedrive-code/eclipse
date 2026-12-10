//! eclipse-gate — the single fail-closed broker between intelligence and the
//! operating system (ADR-0004). This crate is the pure decision core: parsing,
//! derived risk classification, approval tickets and a hash-chained audit log.
//! The D-Bus surface and privileged execution land separately; nothing here
//! ever runs an action.

pub mod audit;
pub mod proposal;
pub mod risk;
pub mod validate;

use std::collections::{HashMap, HashSet};
use std::fmt;

use audit::AuditLog;
use proposal::Action;
use risk::{GateConfig, RiskClass};

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    AllowAudited,
    AllowWithUndo,
    RequireApproval,
    RequireAuth,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::AllowAudited => "allow_audited",
            Decision::AllowWithUndo => "allow_with_undo",
            Decision::RequireApproval => "require_approval",
            Decision::RequireAuth => "require_auth",
        }
    }
}

impl From<RiskClass> for Decision {
    fn from(r: RiskClass) -> Self {
        match r {
            RiskClass::L0 => Decision::AllowAudited,
            RiskClass::L1 => Decision::AllowWithUndo,
            RiskClass::L2 => Decision::RequireApproval,
            RiskClass::L3 => Decision::RequireAuth,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateError {
    /// Proposal unparseable or failed validation. Always a denial.
    Malformed(String),
    Expired,
    UnknownApproval(String),
    ReusedTicket,
    /// The audit log could not durably record the entry; the action must not
    /// proceed (fail-closed).
    Audit(String),
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GateError::Malformed(m) => write!(f, "malformed: {m}"),
            GateError::Expired => write!(f, "expired"),
            GateError::UnknownApproval(id) => write!(f, "unknown or already-used approval {id}"),
            GateError::ReusedTicket => write!(f, "ticket already consumed"),
            GateError::Audit(m) => write!(f, "audit write failed: {m}"),
        }
    }
}

impl std::error::Error for GateError {}

#[derive(Debug, Clone)]
pub struct Submission {
    pub proposal_id: String,
    pub action: Action,
    pub risk: RiskClass,
    pub decision: Decision,
    pub proposal_hash: String,
    /// Present for L2/L3: pass to `approve` after the UI/polkit decision.
    pub approval_id: Option<String>,
    pub expires_at_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub token: String,
    pub proposal_id: String,
    pub action: Action,
    pub risk: RiskClass,
    pub proposal_hash: String,
    pub expires_at_ms: u64,
}

struct Pending {
    proposal_id: String,
    action: Action,
    risk: RiskClass,
    proposal_hash: String,
    expires_at_ms: u64,
    /// Canonical validated args; retained so execution needs no second parse.
    args: serde_json::Value,
}

/// What the executor receives from `consume_plan`: the ticket plus the
/// canonical args that earned it. Args never travel in the ticket string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionPlan {
    pub ticket: Ticket,
    pub args: serde_json::Value,
}

pub struct Gate {
    cfg: GateConfig,
    audit: AuditLog,
    pending: HashMap<String, Pending>,
    tickets: HashMap<String, Ticket>,
    plans: HashMap<String, serde_json::Value>,
    consumed: HashSet<String>,
    approvals_issued: u64,
}

impl Gate {
    pub fn new(cfg: GateConfig) -> Self {
        Self::with_audit(cfg, AuditLog::default())
    }

    /// Constructs a gate that continues an existing (verified) audit log.
    pub fn with_audit(cfg: GateConfig, audit: AuditLog) -> Self {
        Self {
            cfg,
            audit,
            pending: HashMap::new(),
            tickets: HashMap::new(),
            plans: HashMap::new(),
            consumed: HashSet::new(),
            approvals_issued: 0,
        }
    }

    pub fn config(&self) -> &GateConfig {
        &self.cfg
    }

    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }

    /// Entry point for everything the model produces. Any parse or validation
    /// failure is a denial; nothing is ever executed from here.
    pub fn submit(&mut self, json: &str, now_ms: u64) -> Result<Submission, GateError> {
        let proposal = proposal::parse_and_validate(json).map_err(GateError::Malformed)?;
        if proposal.action == Action::NetFetch {
            let url = proposal.args.get("url").and_then(|v| v.as_str()).unwrap_or("");
            if !risk::egress_allowed(url, &self.cfg.egress_allowlist) {
                return Err(GateError::Malformed(format!("egress denied for {url}")));
            }
        }
        let risk = risk::derive(proposal.action, &proposal.args, &self.cfg);
        let decision = Decision::from(risk);
        let proposal_hash = proposal.canonical_hash();

        let (approval_id, expires_at_ms) = match risk {
            RiskClass::L2 | RiskClass::L3 => {
                let exp = now_ms + u64::from(proposal.expires_in_s) * 1000;
                let id = format!("ap-{:016x}-{}", self.approvals_issued, &proposal_hash[..12]);
                self.approvals_issued += 1;
                (Some(id), Some(exp))
            }
            _ => (None, None),
        };

        self.audit
            .append(
                now_ms,
                "proposal.submitted",
                &proposal.id,
                proposal.action.as_str(),
                risk.as_str(),
                decision.as_str(),
                &format!("hash={proposal_hash}"),
            )
            .map_err(|e| GateError::Audit(e.to_string()))?;

        if let (Some(id), Some(exp)) = (&approval_id, expires_at_ms) {
            self.pending.insert(
                id.clone(),
                Pending {
                    proposal_id: proposal.id.clone(),
                    action: proposal.action,
                    risk,
                    proposal_hash: proposal_hash.clone(),
                    expires_at_ms: exp,
                    args: serde_json::Value::Object(proposal.args.into_iter().collect()),
                },
            );
        }

        Ok(Submission {
            proposal_id: proposal.id,
            action: proposal.action,
            risk,
            decision,
            proposal_hash,
            approval_id,
            expires_at_ms,
        })
    }

    /// Called only after the user (L2) or polkit (L3) has consented. Returns a
    /// ticket bound to the proposal hash; the approval itself is single-use.
    pub fn approve(&mut self, approval_id: &str, now_ms: u64) -> Result<Ticket, GateError> {
        let p = self
            .pending
            .get(approval_id)
            .ok_or_else(|| GateError::UnknownApproval(approval_id.into()))?;
        if now_ms > p.expires_at_ms {
            let p = self.pending.remove(approval_id).expect("looked up above");
            self.audit
                .append(
                    now_ms,
                    "approval.expired",
                    &p.proposal_id,
                    p.action.as_str(),
                    p.risk.as_str(),
                    "denied",
                    approval_id,
                )
                .map_err(|e| GateError::Audit(e.to_string()))?;
            return Err(GateError::Expired);
        }
        let p = self.pending.remove(approval_id).expect("looked up above");
        let token = proposal::hex_sha256(
            format!("{}|{}|{}", p.proposal_hash, approval_id, p.expires_at_ms).as_bytes(),
        );
        self.audit
            .append(
                now_ms,
                "approval.granted",
                &p.proposal_id,
                p.action.as_str(),
                p.risk.as_str(),
                Decision::from(p.risk).as_str(),
                approval_id,
            )
            .map_err(|e| GateError::Audit(e.to_string()))?;
        let ticket = Ticket {
            token: token.clone(),
            proposal_id: p.proposal_id.clone(),
            action: p.action,
            risk: p.risk,
            proposal_hash: p.proposal_hash.clone(),
            expires_at_ms: p.expires_at_ms,
        };
        self.tickets.insert(token.clone(), ticket.clone());
        self.plans.insert(token, p.args);
        Ok(ticket)
    }

    /// Marks a ticket as used. Each token is accepted at most once.
    pub fn consume(&mut self, token: &str, now_ms: u64) -> Result<Ticket, GateError> {
        let t = self.take_ticket(token, now_ms)?;
        self.plans.remove(token);
        Ok(t)
    }

    /// Like `consume`, but also yields the canonical validated args so the
    /// executor never re-parses model output.
    pub fn consume_plan(&mut self, token: &str, now_ms: u64) -> Result<ExecutionPlan, GateError> {
        let ticket = self.take_ticket(token, now_ms)?;
        let args = self
            .plans
            .remove(token)
            .ok_or_else(|| GateError::UnknownApproval(format!("no plan for ticket {token}")))?;
        Ok(ExecutionPlan { ticket, args })
    }

    fn take_ticket(&mut self, token: &str, now_ms: u64) -> Result<Ticket, GateError> {
        let t = match self.tickets.get(token) {
            Some(t) => t.clone(),
            None if self.consumed.contains(token) => return Err(GateError::ReusedTicket),
            None => return Err(GateError::UnknownApproval(format!("ticket {token}"))),
        };
        if now_ms > t.expires_at_ms {
            self.audit
                .append(
                    now_ms,
                    "ticket.expired",
                    &t.proposal_id,
                    t.action.as_str(),
                    t.risk.as_str(),
                    "denied",
                    token,
                )
                .map_err(|e| GateError::Audit(e.to_string()))?;
            self.tickets.remove(token);
            self.plans.remove(token);
            return Err(GateError::Expired);
        }
        self.audit
            .append(
                now_ms,
                "ticket.consumed",
                &t.proposal_id,
                t.action.as_str(),
                t.risk.as_str(),
                Decision::from(t.risk).as_str(),
                token,
            )
            .map_err(|e| GateError::Audit(e.to_string()))?;
        self.tickets.remove(token);
        self.consumed.insert(token.to_string());
        Ok(t)
    }

    /// Records that the privileged executor actually ran an allowed action.
    pub fn record_execution(
        &mut self,
        submission: &Submission,
        now_ms: u64,
        outcome: &str,
    ) -> Result<(), GateError> {
        self.audit
            .append(
                now_ms,
                "action.executed",
                &submission.proposal_id,
                submission.action.as_str(),
                submission.risk.as_str(),
                submission.decision.as_str(),
                outcome,
            )
            .map_err(|e| GateError::Audit(e.to_string()))?;
        Ok(())
    }

    /// Same record, addressed by the consumed ticket (the executor's view).
    pub fn record_execution_for(
        &mut self,
        ticket: &Ticket,
        now_ms: u64,
        outcome: &str,
    ) -> Result<(), GateError> {
        self.audit
            .append(
                now_ms,
                "action.executed",
                &ticket.proposal_id,
                ticket.action.as_str(),
                ticket.risk.as_str(),
                Decision::from(ticket.risk).as_str(),
                outcome,
            )
            .map_err(|e| GateError::Audit(e.to_string()))?;
        Ok(())
    }
}
