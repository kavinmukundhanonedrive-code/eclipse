//! Proposal parsing and validation — the only shape the model may submit.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::validate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum RiskHint {
    L0,
    L1,
    L2,
    L3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    FsRead,
    FsWrite,
    FsDelete,
    FsMove,
    AppInstall,
    AppRemove,
    SettingsSet,
    ServiceRestart,
    NetFetch,
    ShellExec,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::FsRead => "fs.read",
            Action::FsWrite => "fs.write",
            Action::FsDelete => "fs.delete",
            Action::FsMove => "fs.move",
            Action::AppInstall => "app.install",
            Action::AppRemove => "app.remove",
            Action::SettingsSet => "settings.set",
            Action::ServiceRestart => "service.restart",
            Action::NetFetch => "net.fetch",
            Action::ShellExec => "shell.exec",
        }
    }

    pub fn parse(s: &str) -> Option<Action> {
        Some(match s {
            "fs.read" => Action::FsRead,
            "fs.write" => Action::FsWrite,
            "fs.delete" => Action::FsDelete,
            "fs.move" => Action::FsMove,
            "app.install" => Action::AppInstall,
            "app.remove" => Action::AppRemove,
            "settings.set" => Action::SettingsSet,
            "service.restart" => Action::ServiceRestart,
            "net.fetch" => Action::NetFetch,
            "shell.exec" => Action::ShellExec,
            _ => return None,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProposal {
    version: u32,
    id: String,
    action: String,
    args: BTreeMap<String, Value>,
    intent: String,
    risk_hint: Option<RiskHint>,
    expires_in_s: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Proposal {
    pub id: String,
    pub action: Action,
    pub args: BTreeMap<String, Value>,
    pub intent: String,
    pub expires_in_s: u32,
    /// Parsed but never trusted for classification; kept for audit only.
    pub risk_hint: Option<RiskHint>,
}

impl Proposal {
    /// Deterministic SHA-256 over version, id, action and canonicalised args.
    /// Intent and risk_hint are excluded: they are advisory text.
    pub fn canonical_hash(&self) -> String {
        let args = serde_json::to_string(&self.args).expect("BTreeMap serialisation cannot fail");
        let canonical = format!("{}|{}|{}|{}", crate::VERSION, self.id, self.action.as_str(), args);
        hex_sha256(canonical.as_bytes())
    }
}

pub fn hex_sha256(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn parse_and_validate(json: &str) -> Result<Proposal, String> {
    if json.len() > 64 * 1024 {
        return Err("proposal exceeds 64 KiB".into());
    }
    let raw: RawProposal = serde_json::from_str(json).map_err(|e| format!("malformed proposal: {e}"))?;

    if raw.version != crate::VERSION {
        return Err(format!("unsupported version {}", raw.version));
    }
    if !is_uuid(&raw.id) {
        return Err("id is not a UUID".into());
    }
    let action = Action::parse(&raw.action).ok_or_else(|| format!("unknown action {:?}", raw.action))?;
    if raw.intent.len() > 500 {
        return Err("intent exceeds 500 chars".into());
    }
    if raw.args.len() > 16 {
        return Err("args exceeds 16 properties".into());
    }
    let expires_in_s = raw.expires_in_s.unwrap_or(30);
    if !(5..=120).contains(&expires_in_s) {
        return Err(format!("expires_in_s {expires_in_s} outside 5..=120"));
    }
    validate::validate_args(action, &raw.args)?;

    Ok(Proposal {
        id: raw.id,
        action,
        args: raw.args,
        intent: raw.intent,
        expires_in_s,
        risk_hint: raw.risk_hint,
    })
}

fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
        && b.iter().enumerate().all(|(i, &c)| {
            [8, 13, 18, 23].contains(&i) || c.is_ascii_hexdigit()
        })
}
