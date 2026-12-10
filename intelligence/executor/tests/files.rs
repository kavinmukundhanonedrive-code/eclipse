use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use eclipse_executor::{Backend, BackendError, FileBackend};
#[cfg(unix)]
use eclipse_executor::{ExecError, Executor};
use eclipse_gate::proposal::Action;
#[cfg(unix)]
use eclipse_gate::risk::GateConfig;
#[cfg(unix)]
use eclipse_gate::Gate;
use serde_json::{json, Value};

#[cfg(unix)]
const T0: u64 = 1_000_000;

fn sandbox(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "eclipse-{tag}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[cfg(unix)]
fn gate_with_home(home: &PathBuf) -> Gate {
    Gate::new(GateConfig {
        home_root: path_str(home),
        read_roots: vec![path_str(home)],
        egress_allowlist: vec![],
    })
}

#[cfg(unix)]
fn approved_token(g: &mut Gate, body: &str) -> String {
    let s = g.submit(body, T0).unwrap();
    g.approve(s.approval_id.as_ref().expect("L2/L3"), T0 + 1)
        .unwrap()
        .token
}

#[test]
fn atomic_write_replaces_content_and_digests_it() {
    let home = sandbox("write");
    let mut backend = FileBackend::new(&home).unwrap();
    let target = home.join("note.txt");
    fs::write(&target, b"old").unwrap();

    let out = backend
        .run(
            Action::FsWrite,
            &json!({"path": path_str(&target), "content_b64": b64(b"new contents")}),
        )
        .unwrap();
    assert!(out.starts_with("wrote 12 bytes sha256:"));
    assert_eq!(fs::read(&target).unwrap(), b"new contents");

    backend
        .run(
            Action::FsWrite,
            &json!({"path": path_str(&target), "content_b64": b64(b"!!"), "mode": "append"}),
        )
        .unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"new contents!!");
    fs::remove_dir_all(&home).ok();
}

#[test]
fn symlinks_are_refused_anywhere_in_the_path() {
    let home = sandbox("symlink");
    let outside = sandbox("outside");

    #[cfg(unix)]
    {
        let mut backend = FileBackend::new(&home).unwrap();
        std::os::unix::fs::symlink(&outside, home.join("evil")).unwrap();
        let err = backend
            .run(
                Action::FsWrite,
                &json!({"path": path_str(&home.join("evil/f.txt")), "content_b64": b64(b"x")}),
            )
            .unwrap_err();
        assert!(err.to_string().contains("symlink"), "{err}");
        assert!(!outside.join("f.txt").exists());

        std::os::unix::fs::symlink("/etc", home.join("etc-link")).unwrap();
        let err = backend
            .run(
                Action::FsDelete,
                &json!({"path": path_str(&home.join("etc-link/passwd")), "permanent": true}),
            )
            .unwrap_err();
        assert!(err.to_string().contains("symlink"), "{err}");
    }
    let _ = &outside;
    fs::remove_dir_all(&home).ok();
    fs::remove_dir_all(&outside).ok();
}

#[test]
fn outside_the_user_root_is_refused() {
    let home = sandbox("outside-refused");
    let other = sandbox("other");
    fs::write(other.join("keep.txt"), b"keep").unwrap();
    let mut backend = FileBackend::new(&home).unwrap();

    let err = backend
        .run(
            Action::FsDelete,
            &json!({"path": path_str(&other.join("keep.txt")), "permanent": true}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("outside the user root"), "{err}");
    assert!(other.join("keep.txt").exists());
    fs::remove_dir_all(&home).ok();
    fs::remove_dir_all(&other).ok();
}

#[test]
fn directories_and_trash_deletes_are_refused() {
    let home = sandbox("dirs");
    fs::create_dir(home.join("sub")).unwrap();
    fs::write(home.join("f.txt"), b"x").unwrap();
    let mut backend = FileBackend::new(&home).unwrap();

    let err = backend
        .run(
            Action::FsDelete,
            &json!({"path": path_str(&home.join("sub")), "permanent": true}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("directory"), "{err}");

    let err = backend
        .run(
            Action::FsDelete,
            &json!({"path": path_str(&home.join("f.txt")), "permanent": false}),
        )
        .unwrap_err();
    assert!(err.to_string().contains("trash"), "{err}");
    assert!(home.join("f.txt").exists());
    fs::remove_dir_all(&home).ok();
}

#[test]
fn move_stays_inside_the_root() {
    let home = sandbox("move");
    fs::write(home.join("a.txt"), b"data").unwrap();
    let mut backend = FileBackend::new(&home).unwrap();

    backend
        .run(
            Action::FsMove,
            &json!({"from": path_str(&home.join("a.txt")), "to": path_str(&home.join("b.txt"))}),
        )
        .unwrap();
    assert!(!home.join("a.txt").exists());
    assert_eq!(fs::read(home.join("b.txt")).unwrap(), b"data");
    fs::remove_dir_all(&home).ok();
}

#[test]
fn bad_base64_and_unknown_actions_fail_closed() {
    let home = sandbox("bad-input");
    let mut backend = FileBackend::new(&home).unwrap();
    let err = backend
        .run(
            Action::FsWrite,
            &json!({"path": path_str(&home.join("x")), "content_b64": "not base64!!"}),
        )
        .unwrap_err();
    assert!(matches!(err, BackendError(_)));

    let err = backend
        .run(Action::AppInstall, &json!({"source": "apt", "id": "htop"}))
        .unwrap_err();
    assert!(err.to_string().contains("no file backend"), "{err}");
    fs::remove_dir_all(&home).ok();
}

#[cfg(unix)]
#[test]
fn end_to_end_l2_delete_runs_once_and_leaves_an_audit_trail() {
    let home = sandbox("e2e");
    let downloads = home.join("Downloads");
    fs::create_dir_all(&downloads).unwrap();
    let target = downloads.join("old.iso");
    fs::write(&target, b"junk").unwrap();

    let mut gate = gate_with_home(&home);
    let body = json!({
        "version": 1,
        "id": "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6",
        "action": "fs.delete",
        "args": {"path": path_str(&target), "permanent": true},
        "intent": "free space"
    })
    .to_string();
    let token = approved_token(&mut gate, &body);

    let backend = FileBackend::new(&home).unwrap();
    let mut ex = Executor::new(gate, backend);
    let report = ex.execute(&token, T0 + 2000).unwrap();
    assert_eq!(report.outcome, "deleted");
    assert!(!target.exists());
    assert!(matches!(
        ex.execute(&token, T0 + 3000),
        Err(ExecError::Gate(eclipse_gate::GateError::ReusedTicket))
    ));

    let gate = ex.into_gate();
    assert!(gate.audit().verify().is_ok());
    let kinds: Vec<_> = gate.audit().entries().iter().map(|e| e.kind.clone()).collect();
    assert!(kinds.contains(&"ticket.consumed".to_string()));
    assert!(kinds.contains(&"action.executed".to_string()));
    fs::remove_dir_all(&home).ok();
}

#[cfg(unix)]
#[test]
fn end_to_end_outside_root_is_refused_even_with_an_l3_ticket() {
    let home = sandbox("e2e-l3");
    let victim_dir = sandbox("victim");
    let victim = victim_dir.join("important.txt");
    fs::write(&victim, b"keep").unwrap();

    let mut gate = gate_with_home(&home);
    let body = json!({
        "version": 1,
        "id": "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6",
        "action": "fs.delete",
        "args": {"path": path_str(&victim), "permanent": true},
        "intent": "test"
    })
    .to_string();
    let token = approved_token(&mut gate, &body);

    let backend = FileBackend::new(&home).unwrap();
    let mut ex = Executor::new(gate, backend);
    let err = ex.execute(&token, T0 + 2000).unwrap_err();
    assert!(matches!(err, ExecError::Backend(_)), "{err:?}");
    assert!(victim.exists());
    fs::remove_dir_all(&home).ok();
    fs::remove_dir_all(&victim_dir).ok();
}

#[test]
fn value_helpers_are_never_trusted_for_types() {
    let home = sandbox("types");
    let mut backend = FileBackend::new(&home).unwrap();
    let err = backend
        .run(Action::FsDelete, &json!({"path": 42, "permanent": true}))
        .unwrap_err();
    assert!(err.to_string().contains("path must be a string"), "{err}");
    let err = backend
        .run(Action::FsDelete, &Value::Null)
        .unwrap_err();
    assert!(err.to_string().contains("path must be a string"), "{err}");
    fs::remove_dir_all(&home).ok();
}
