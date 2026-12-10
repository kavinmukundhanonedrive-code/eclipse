//! Tamper-evident audit log: each entry commits to its predecessor's hash.
//! Optionally backed by a JSONL sink; if the sink cannot write, the entry is
//! not recorded and the caller must treat the action as failed (fail-closed).

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// Durable destination for audit entries (e.g. JSONL file, syslog shim).
/// Send so the gate can live behind a Mutex in the D-Bus server thread.
pub trait AuditSink: fmt::Debug + Send {
    fn write(&mut self, entry: &AuditEntry) -> io::Result<()>;
}

/// Append-only JSONL file: one entry per line, flushed and synced per write.
#[derive(Debug)]
pub struct JsonlSink {
    file: File,
}

impl JsonlSink {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self { file })
    }
}

impl AuditSink for JsonlSink {
    fn write(&mut self, entry: &AuditEntry) -> io::Result<()> {
        let line = serde_json::to_string(entry).map_err(io::Error::other)?;
        self.file.write_all(line.as_bytes())?;
        self.file.write_all(b"\n")?;
        self.file.flush()?;
        self.file.sync_data()
    }
}

#[derive(Default)]
pub struct AuditLog {
    entries: Vec<AuditEntry>,
    sink: Option<Box<dyn AuditSink>>,
}

impl fmt::Debug for AuditLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuditLog")
            .field("entries", &self.entries.len())
            .field("sink", &self.sink.is_some())
            .finish()
    }
}

impl AuditLog {
    pub fn with_sink(sink: Box<dyn AuditSink>) -> Self {
        Self { entries: Vec::new(), sink: Some(sink) }
    }

    /// Opens a JsonlSink and replays any existing log, verifying the chain.
    /// A tampered or broken log fails to open, so a restart is refused.
    pub fn open_jsonl(path: impl AsRef<Path>) -> io::Result<Self> {
        let sink = Box::new(JsonlSink::open(&path)?);
        let existing = load_entries(path.as_ref())?;
        let mut log = Self::with_sink(sink);
        log.entries = existing;
        log.verify().map_err(io::Error::other)?;
        Ok(log)
    }

    /// Verifies a JSONL file without opening it for append.
    pub fn load_jsonl(path: impl AsRef<Path>) -> io::Result<Self> {
        let entries = load_entries(path.as_ref())?;
        let log = Self { entries, sink: None };
        log.verify().map_err(io::Error::other)?;
        Ok(log)
    }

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
    ) -> io::Result<&AuditEntry> {
        let prev_hash = self.entries.last().map(|e| e.hash.clone()).unwrap_or_else(|| GENESIS.into());
        let seq = self.entries.len() as u64;
        let hash = entry_hash(seq, ts_ms, kind, proposal_id, action, risk, decision, detail, &prev_hash);
        let entry = AuditEntry {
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
        };
        if let Some(sink) = self.sink.as_mut() {
            sink.write(&entry)?;
        }
        self.entries.push(entry);
        Ok(self.entries.last().expect("just pushed"))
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

fn load_entries(path: &Path) -> io::Result<Vec<AuditEntry>> {
    let file = File::open(path)?;
    let mut entries = Vec::new();
    for (lineno, line) in BufReader::new(file).lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            return Err(io::Error::other(format!("line {}: blank line", lineno + 1)));
        }
        let entry: AuditEntry = serde_json::from_str(&line)
            .map_err(|e| io::Error::other(format!("line {}: {e}", lineno + 1)))?;
        entries.push(entry);
    }
    Ok(entries)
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
        log.append(1, "proposal.submitted", "p1", "fs.read", "L0", "allow_audited", "hash=a").unwrap();
        log.append(2, "action.executed", "p1", "fs.read", "L0", "allow_audited", "ok").unwrap();
        log.append(3, "proposal.submitted", "p2", "shell.exec", "L3", "require_auth", "hash=b").unwrap();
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