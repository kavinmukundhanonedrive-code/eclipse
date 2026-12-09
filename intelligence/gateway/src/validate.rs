//! Strict per-action argument validation. Stricter than the JSON schema on
//! purpose: actions the schema under-specifies (fs.move, app.remove,
//! service.restart, net.fetch) are fully pinned here (fail-closed).

use std::collections::BTreeMap;

use serde_json::Value;

use crate::proposal::Action;

pub const READONLY_DIAG_BINS: &[&str] = &[
    "uname", "uptime", "free", "df", "du", "lsblk", "journalctl", "systemctl", "ip", "ss", "ps",
    "id", "whoami", "lscpu", "sensors",
];
pub const BUILD_TOOLS_BINS: &[&str] = &[
    "cargo", "rustc", "make", "gcc", "g++", "cc", "cmake", "ninja", "pkg-config", "git", "ld",
    "ar", "strip",
];

pub fn validate_args(action: Action, args: &BTreeMap<String, Value>) -> Result<(), String> {
    match action {
        Action::FsRead => {
            path(args, "path")?;
        }
        Action::FsWrite => {
            path(args, "path")?;
            let content = string(args, "content_b64")?;
            if content.len() > 1_398_104 {
                return Err("content_b64 exceeds 1 MiB decoded".into());
            }
            if !content.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/' || c == b'=') {
                return Err("content_b64 is not base64".into());
            }
            if let Some(mode) = args.get("mode") {
                match mode.as_str() {
                    Some("atomic") | Some("append") => {}
                    _ => return Err("mode must be atomic or append".into()),
                }
            }
        }
        Action::FsDelete => {
            path(args, "path")?;
            if !matches!(args.get("permanent").and_then(Value::as_bool), Some(_)) {
                return Err("permanent must be a boolean".into());
            }
        }
        Action::FsMove => {
            path(args, "from")?;
            path(args, "to")?;
        }
        Action::AppInstall => {
            match args.get("source").and_then(Value::as_str) {
                Some("apt") | Some("flatpak") => {}
                _ => return Err("source must be apt or flatpak".into()),
            }
            package_id(args, "id")?;
        }
        Action::AppRemove => {
            package_id(args, "id")?;
        }
        Action::SettingsSet => {
            identifier(args, "namespace")?;
            identifier(args, "key")?;
            if !args.contains_key("value") {
                return Err("value is required".into());
            }
        }
        Action::ServiceRestart => {
            let unit = identifier(args, "unit")?;
            if unit.ends_with(".service") && unit.contains('/') {
                return Err("unit must not be a path".into());
            }
        }
        Action::NetFetch => {
            let url = string(args, "url")?;
            if url.len() > 2048 || url.chars().any(char::is_whitespace) {
                return Err("url is malformed".into());
            }
            let lower = url.to_ascii_lowercase();
            if !(lower.starts_with("http://") || lower.starts_with("https://")) {
                return Err("url must be http(s)".into());
            }
        }
        Action::ShellExec => {
            let profile = match args.get("profile").and_then(Value::as_str) {
                Some(p @ ("readonly-diag" | "build-tools")) => p,
                _ => return Err("profile must be readonly-diag or build-tools".into()),
            };
            let argv = args.get("argv").and_then(Value::as_array).ok_or("argv must be an array")?;
            if argv.is_empty() || argv.len() > 32 {
                return Err("argv must have 1..=32 entries".into());
            }
            let mut items = Vec::with_capacity(argv.len());
            for v in argv {
                let s = v.as_str().ok_or("argv entries must be strings")?;
                if s.len() > 512 || s.contains('\0') {
                    return Err("argv entry is malformed".into());
                }
                items.push(s);
            }
            let allowed = if profile == "readonly-diag" { READONLY_DIAG_BINS } else { BUILD_TOOLS_BINS };
            if !allowed.contains(&items[0]) {
                return Err(format!("binary {:?} not allowed in profile {profile}", items[0]));
            }
        }
    }
    Ok(())
}

fn path(args: &BTreeMap<String, Value>, key: &str) -> Result<(), String> {
    let p = string(args, key)?;
    if !p.starts_with('/') {
        return Err(format!("{key} must be absolute"));
    }
    if p.len() > 4096 || p.contains('\0') {
        return Err(format!("{key} is malformed"));
    }
    if p.split('/').any(|seg| seg == ".." || seg == ".") {
        return Err(format!("{key} must not contain . or .. segments"));
    }
    Ok(())
}

fn string<'a>(args: &'a BTreeMap<String, Value>, key: &str) -> Result<&'a str, String> {
    args.get(key).and_then(Value::as_str).ok_or_else(|| format!("{key} must be a string"))
}

fn identifier<'a>(args: &'a BTreeMap<String, Value>, key: &str) -> Result<&'a str, String> {
    let s = string(args, key)?;
    if s.is_empty()
        || s.len() > 128
        || !s.bytes().all(|c| c.is_ascii_alphanumeric() || b"._@:-".contains(&c))
    {
        return Err(format!("{key} has invalid characters"));
    }
    Ok(s)
}

fn package_id(args: &BTreeMap<String, Value>, key: &str) -> Result<(), String> {
    identifier(args, key).map(|_| ())
}
