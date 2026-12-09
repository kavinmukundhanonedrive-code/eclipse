//! Tamper-evident audit log: each entry commits to its predecessor's hash.

use sha2::{Digest, Sha256};

const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub seq: u64,
    pub ts_ms: u64,
    pub kind: String,
    pub proposal_id: String,
    pub action: String,
    pub risk: String,
    pub decision: String,
    pub detail: String,
    pub prev_hash: String,
    pub hash: String,
}

#[derive(Debug, Default)]
pub struct AuditLog {
    entries: Vec<AuditEntry>,
}

impl AuditLog {
    #[allow(clippy::too_many_arguments)]
    pub fn append(
        &mut self,
        ts_ms: u64,
        kind: &str,
        proposal_id: &str,
        action: &str,
        risk: &str,
        decision: &str,
        detail: &str,
    ) -> &AuditEntry {
        let prev_hash = self.entries.last().map(|e| e.hash.clone()).unwrap_or_else(|| GENESIS.into());
        let seq = self.entries.len() as u64;
        let hash = entry_hash(seq, ts_ms, kind, proposal_id, action, risk, decision, detail, &prev_hash);
        self.entries.push(AuditEntry {
            seq,
            ts_ms,
            kind: kind.into(),
            proposal_id: proposal_id.into(),
            action: action.into(),
            risk: risk.into(),
            decision: decision.into(),
            detail: detail.into(),
            prev_hash,
            hash,
        });
        self.entries.last().expect("just pushed")
    }

    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    /// Recomputes the whole chain. Any mutated field, reordered or dropped
    /// entry makes this fail.
    pub fn verify(&self) -> Result<(), String> {
        let mut prev = GENESIS.to_string();
        for (i, e) in self.entries.iter().enumerate() {
            if e.seq != i as u64 {
                return Err(format!("entry {i}: seq mismatch"));
            }
            if e.prev_hash != prev {
                return Err(format!("entry {i}: prev_hash mismatch"));
            }
            let want = entry_hash(e.seq, e.ts_ms, &e.kind, &e.proposal_id, &e.action, &e.risk, &e.decision, &e.detail, &e.prev_hash);
            if want != e.hash {
                return Err(format!("entry {i}: hash mismatch"));
            }
            prev = e.hash.clone();
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn entry_hash(
    seq: u64,
    ts_ms: u64,
    kind: &str,
    proposal_id: &str,
    action: &str,
    risk: &str,
    decision: &str,
    detail: &str,
    prev_hash: &str,
) -> String {
    let canonical = format!("{seq}|{ts_ms}|{kind}|{proposal_id}|{action}|{risk}|{decision}|{detail}|{prev_hash}");
    let mut h = Sha256::new();
    h.update(canonical.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeded() -> AuditLog {
        let mut log = AuditLog::default();
        log.append(1, "proposal.submitted", "p1", "fs.read", "L0", "allow_audited", "hash=a");
        log.append(2, "action.executed", "p1", "fs.read", "L0", "allow_audited", "ok");
        log.append(3, "proposal.submitted", "p2", "shell.exec", "L3", "require_auth", "hash=b");
        log
    }

    #[test]
    fn chain_verifies() {
        assert!(seeded().verify().is_ok());
    }

    #[test]
    fn mutated_field_breaks_chain() {
        let mut log = seeded();
        log.entries[1].detail = "tampered".into();
        assert!(log.verify().is_err());
    }

    #[test]
    fn dropped_entry_breaks_chain() {
        let mut log = seeded();
        log.entries.remove(1);
        assert!(log.verify().is_err());
    }

    #[test]
    fn reordered_entries_break_chain() {
        let mut log = seeded();
        log.entries.swap(0, 2);
        assert!(log.verify().is_err());
    }
}

