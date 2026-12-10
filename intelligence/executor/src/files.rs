//! File broker: user-root mutations only, no symlinks anywhere in the path,
//! atomic writes via temp-file + rename. Anything outside the user root —
//! including every L3 path — is refused here; privileged file changes need a
//! separate helper per ADR-0006.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use eclipse_gate::proposal::Action;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{Backend, BackendError};

pub struct FileBackend {
    home: PathBuf,
}

impl FileBackend {
    pub fn new(home_root: impl AsRef<Path>) -> Result<Self, BackendError> {
        let mut home = fs::canonicalize(home_root.as_ref())
            .map_err(|e| BackendError(format!("user root unavailable: {e}")))?;
        // canonicalize() yields \\?\C:\... on Windows; strip it so prefix
        // checks compare against paths as the gate emits them.
        if let Some(s) = home.to_str() {
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                home = PathBuf::from(stripped);
            }
        }
        Ok(Self { home })
    }

    fn checked(&self, raw: &str) -> Result<PathBuf, BackendError> {
        let path = Path::new(raw);
        if !path.is_absolute() {
            return Err(BackendError(format!("{raw}: not absolute")));
        }
        if path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
        {
            return Err(BackendError(format!("{raw}: dot segments refused")));
        }
        if !within(&self.home, path) {
            return Err(BackendError(format!("{raw}: outside the user root")));
        }
        no_symlinks(path)?;
        Ok(path.to_path_buf())
    }

    fn write(&self, args: &Value) -> Result<String, BackendError> {
        let path = self.checked(str_arg(args, "path")?)?;
        let data = decode_b64(str_arg(args, "content_b64")?)?;
        let mode = args.get("mode").and_then(Value::as_str).unwrap_or("atomic");
        match mode {
            "atomic" => {
                let parent = path
                    .parent()
                    .ok_or_else(|| BackendError("target has no parent".into()))?;
                let tmp = parent.join(format!(
                    ".eclipse-tmp-{}-{:x}",
                    std::process::id(),
                    data.len() as u64 ^ hash(&data)[0] as u64
                ));
                {
                    let mut f = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&tmp)
                        .map_err(|e| BackendError(format!("temp create failed: {e}")))?;
                    f.write_all(&data)
                        .map_err(|e| BackendError(format!("temp write failed: {e}")))?;
                    f.sync_all()
                        .map_err(|e| BackendError(format!("temp sync failed: {e}")))?;
                }
                fs::rename(&tmp, &path).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    BackendError(format!("rename failed: {e}"))
                })?;
            }
            "append" => {
                let mut f = OpenOptions::new()
                    .append(true)
                    .create(true)
                    .open(&path)
                    .map_err(|e| BackendError(format!("append open failed: {e}")))?;
                f.write_all(&data)
                    .map_err(|e| BackendError(format!("append failed: {e}")))?;
                f.sync_all()
                    .map_err(|e| BackendError(format!("append sync failed: {e}")))?;
            }
            other => return Err(BackendError(format!("unknown write mode {other}"))),
        }
        Ok(format!("wrote {} bytes sha256:{}", data.len(), hex(&hash(&data))))
    }

    fn delete(&self, args: &Value) -> Result<String, BackendError> {
        let path = self.checked(str_arg(args, "path")?)?;
        if args.get("permanent").and_then(Value::as_bool) != Some(true) {
            return Err(BackendError(
                "trash move is not implemented; only permanent deletes".into(),
            ));
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| BackendError(format!("stat failed: {e}")))?;
        if meta.is_dir() {
            return Err(BackendError("directory deletes are refused".into()));
        }
        fs::remove_file(&path).map_err(|e| BackendError(format!("delete failed: {e}")))?;
        Ok("deleted".into())
    }

    fn move_file(&self, args: &Value) -> Result<String, BackendError> {
        let from = self.checked(str_arg(args, "from")?)?;
        let to = self.checked(str_arg(args, "to")?)?;
        let meta = fs::symlink_metadata(&from)
            .map_err(|e| BackendError(format!("stat failed: {e}")))?;
        if meta.is_dir() {
            return Err(BackendError("directory moves are refused".into()));
        }
        fs::rename(&from, &to).map_err(|e| BackendError(format!("move failed: {e}")))?;
        Ok("moved".into())
    }
}

impl Backend for FileBackend {
    fn run(&mut self, action: Action, args: &Value) -> Result<String, BackendError> {
        match action {
            Action::FsWrite => self.write(args),
            Action::FsDelete => self.delete(args),
            Action::FsMove => self.move_file(args),
            other => Err(BackendError(format!(
                "no file backend for {}",
                other.as_str()
            ))),
        }
    }
}

fn within(root: &Path, p: &Path) -> bool {
    p == root || p.strip_prefix(root).is_ok()
}

fn no_symlinks(p: &Path) -> Result<(), BackendError> {
    let mut cur = PathBuf::new();
    for c in p.components() {
        cur.push(c);
        match fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(BackendError(format!(
                    "{}: symlink components refused",
                    cur.display()
                )));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(BackendError(format!("stat failed: {e}"))),
        }
    }
    Ok(())
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, BackendError> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| BackendError(format!("{key} must be a string")))
}

fn decode_b64(s: &str) -> Result<Vec<u8>, BackendError> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(s)
        .map_err(|e| BackendError(format!("content_b64 invalid: {e}")))
}

fn hash(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}
