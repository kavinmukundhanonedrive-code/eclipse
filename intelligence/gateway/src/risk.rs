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
}

impl Default for GateConfig {
    fn default() -> Self {
        Self {
            home_root: "/home/user".into(),
            read_roots: vec!["/home/user".into(), "/tmp".into(), "/var/log".into()],
        }
    }
}

pub fn derive(action: Action, args: &BTreeMap<String, Value>, cfg: &GateConfig) -> RiskClass {
    match action {
        Action::FsRead => {
            if str_arg(args, "path").is_some_and(|p| cfg.read_roots.iter().any(|r| under(r, p))) {
                RiskClass::L0
            } else {
                RiskClass::L2
            }
        }
        Action::FsWrite => {
            if str_arg(args, "path").is_some_and(|p| under(&cfg.home_root, p)) {
                RiskClass::L1
            } else {
                RiskClass::L3
            }
        }
        Action::FsDelete => {
            let permanent = args.get("permanent").and_then(Value::as_bool).unwrap_or(true);
            match str_arg(args, "path") {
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
            let from_ok = str_arg(args, "from").is_some_and(|p| under(&cfg.home_root, p));
            let to_ok = str_arg(args, "to").is_some_and(|p| under(&cfg.home_root, p));
            if from_ok && to_ok {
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
