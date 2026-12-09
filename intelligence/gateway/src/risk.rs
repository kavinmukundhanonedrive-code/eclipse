//! Risk derivation. The class is always computed here from the action and its
//! arguments; a model-supplied risk_hint is never consulted (ADR-0004).

use std::collections::BTreeMap;

use serde_json::Value;

use crate::proposal::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskClass {
    L0,
    L1,
    L2,
    L3,
}

impl RiskClass {
    pub fn as_str(self) -> &'static str {
        match self {
            RiskClass::L0 => "L0",
            RiskClass::L1 => "L1",
            RiskClass::L2 => "L2",
            RiskClass::L3 => "L3",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GateConfig {
    pub home_root: String,
    pub read_roots: Vec<String>,
    /// Exact hosts, or `*.suffix` wildcards. Empty means deny all egress.
    pub egress_allowlist: Vec<String>,
}

impl Default for GateConfig {
    fn default() -> Self {
        Self {
            home_root: "/home/user".into(),
            read_roots: vec!["/home/user".into(), "/tmp".into(), "/var/log".into()],
            egress_allowlist: Vec::new(),
        }
    }
}

pub fn derive(action: Action, args: &BTreeMap<String, Value>, cfg: &GateConfig) -> RiskClass {
    match action {
        Action::FsRead => {
            if sensitive(cfg, str_arg(args, "path").unwrap_or("")) {
                RiskClass::L2
            } else if str_arg(args, "path").is_some_and(|p| cfg.read_roots.iter().any(|r| under(r, p))) {
                RiskClass::L0
            } else {
                RiskClass::L2
            }
        }
        Action::FsWrite => {
            if sensitive(cfg, str_arg(args, "path").unwrap_or("")) {
                RiskClass::L3
            } else if str_arg(args, "path").is_some_and(|p| under(&cfg.home_root, p)) {
                RiskClass::L1
            } else {
                RiskClass::L3
            }
        }
        Action::FsDelete => {
            let permanent = args.get("permanent").and_then(Value::as_bool).unwrap_or(true);
            match str_arg(args, "path") {
                Some(p) if sensitive(cfg, p) => RiskClass::L3,
                Some(p) if under(&cfg.home_root, p) => {
                    if permanent {
                        RiskClass::L2
                    } else {
                        RiskClass::L1
                    }
                }
                _ => RiskClass::L3,
            }
        }
        Action::FsMove => {
            let from = str_arg(args, "from").unwrap_or("");
            let to = str_arg(args, "to").unwrap_or("");
            if sensitive(cfg, from) || sensitive(cfg, to) {
                RiskClass::L3
            } else if under(&cfg.home_root, from) && under(&cfg.home_root, to) {
                RiskClass::L1
            } else {
                RiskClass::L3
            }
        }
        Action::AppInstall | Action::AppRemove => RiskClass::L2,
        Action::SettingsSet => {
            if str_arg(args, "namespace").is_some_and(|ns| ns == "user" || ns.starts_with("user.")) {
                RiskClass::L1
            } else {
                RiskClass::L3
            }
        }
        Action::ServiceRestart => RiskClass::L3,
        Action::NetFetch => RiskClass::L1,
        Action::ShellExec => RiskClass::L3,
    }
}

fn str_arg<'a>(args: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn under(root: &str, p: &str) -> bool {
    p == root || p.strip_prefix(root).is_some_and(|rest| rest.starts_with('/'))
}

/// Credentials, keyrings and boot/security config are never routine targets
/// (ADR-0004): writes/moves/deletes there are L3, reads need approval.
fn sensitive(cfg: &GateConfig, p: &str) -> bool {
    if p.is_empty() {
        return false;
    }
    const HOME_SECRETS: &[&str] = &[
        ".ssh",
        ".gnupg",
        ".local/share/keyrings",
        ".password-store",
        ".config/gh",
        ".docker/config.json",
    ];
    if HOME_SECRETS.iter().any(|s| under(&format!("{}/{s}", cfg.home_root), p)) {
        return true;
    }
    const SYSTEM_SECRETS: &[&str] = &[
        "/etc/shadow",
        "/etc/gshadow",
        "/etc/sudoers",
        "/etc/sudoers.d",
        "/etc/pam.d",
        "/etc/polkit-1",
        "/etc/securetty",
        "/etc/default/grub",
        "/etc/grub.d",
        "/boot",
        "/efi",
        "/root",
        "/var/lib/eclipse/keys",
    ];
    SYSTEM_SECRETS.iter().any(|r| under(r, p))
}

pub fn egress_allowed(url: &str, allowlist: &[String]) -> bool {
    let Some(host) = host_of(url) else {
        return false;
    };
    allowlist.iter().any(|entry| {
        if let Some(suffix) = entry.strip_prefix("*.") {
            host.len() > suffix.len()
                && host.ends_with(suffix)
                && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
        } else {
            entry.eq_ignore_ascii_case(host)
        }
    })
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') || authority.starts_with('[') {
        return None;
    }
    let host = authority.rsplit_once(':').map_or(authority, |(h, _)| h);
    Some(host).filter(|h| !h.is_empty())
}
