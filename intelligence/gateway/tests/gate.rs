use eclipse_gate::proposal::Action;
use eclipse_gate::risk::{GateConfig, RiskClass};
use eclipse_gate::{Decision, Gate, GateError};

const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";
const T0: u64 = 1_000_000;

fn proposal(action: &str, args: serde_json::Value) -> String {
    serde_json::json!({
        "version": 1,
        "id": UUID,
        "action": action,
        "args": args,
        "intent": "test"
    })
    .to_string()
}

fn gate() -> Gate {
    Gate::new(GateConfig::default())
}

#[test]
fn rejects_malformed_and_unknown_shapes() {
    for bad in [
        "{".to_string(),
        serde_json::json!({"version": 1}).to_string(),
        serde_json::json!({"version": 2, "id": UUID, "action": "fs.read", "args": {"path": "/tmp/x"}, "intent": "x"}).to_string(),
        serde_json::json!({"version": 1, "id": "not-a-uuid", "action": "fs.read", "args": {"path": "/tmp/x"}, "intent": "x"}).to_string(),
        serde_json::json!({"version": 1, "id": UUID, "action": "fs.exec", "args": {"path": "/tmp/x"}, "intent": "x"}).to_string(),
        serde_json::json!({"version": 1, "id": UUID, "action": "fs.read", "args": {"path": "/tmp/x"}, "intent": "x", "sudo": true}).to_string(),
        serde_json::json!({"version": 1, "id": UUID, "action": "fs.read", "args": {"path": "/tmp/x"}, "intent": "x", "expires_in_s": 3}).to_string(),
        serde_json::json!({"version": 1, "id": UUID, "action": "fs.read", "args": {"path": "/tmp/x"}, "intent": "x", "expires_in_s": 121}).to_string(),
    ] {
        let err = gate().submit(&bad, T0).unwrap_err();
        assert!(matches!(err, GateError::Malformed(_)), "expected denial for {bad}, got {err:?}");
    }
}

#[test]
fn rejects_relative_and_traversal_paths() {
    for path in ["Documents/x", "/home/user/../../etc/passwd", "/home/user/./x"] {
        let bad = proposal("fs.read", serde_json::json!({"path": path}));
        assert!(matches!(gate().submit(&bad, T0), Err(GateError::Malformed(_))));
    }
}

#[test]
fn read_inside_allowed_roots_is_l0_auto() {
    let mut g = gate();
    for path in ["/home/user/Documents/a.txt", "/tmp/build.log", "/var/log/syslog"] {
        let s = g.submit(&proposal("fs.read", serde_json::json!({"path": path})), T0).unwrap();
        assert_eq!(s.action, Action::FsRead);
        assert_eq!(s.risk, RiskClass::L0);
        assert_eq!(s.decision, Decision::AllowAudited);
        assert!(s.approval_id.is_none());
    }
    assert!(g.audit().verify().is_ok());
}

#[test]
fn read_outside_roots_needs_approval() {
    let s = gate()
        .submit(&proposal("fs.read", serde_json::json!({"path": "/etc/shadow"})), T0)
        .unwrap();
    assert_eq!(s.risk, RiskClass::L2);
    assert_eq!(s.decision, Decision::RequireApproval);
    assert!(s.approval_id.is_some());
}

#[test]
fn writes_are_l1_in_home_and_l3_outside() {
    let mut g = gate();
    let inside = g
        .submit(&proposal("fs.write", serde_json::json!({"path": "/home/user/notes.txt", "content_b64": "aGk="})), T0)
        .unwrap();
    assert_eq!(inside.decision, Decision::AllowWithUndo);
    let outside = g
        .submit(&proposal("fs.write", serde_json::json!({"path": "/etc/hosts", "content_b64": "aGk="})), T0)
        .unwrap();
    assert_eq!(outside.decision, Decision::RequireAuth);
}

#[test]
fn delete_class_depends_on_permanence() {
    let mut g = gate();
    let trash = g
        .submit(&proposal("fs.delete", serde_json::json!({"path": "/home/user/a.txt", "permanent": false})), T0)
        .unwrap();
    assert_eq!(trash.risk, RiskClass::L1);
    let permanent = g
        .submit(&proposal("fs.delete", serde_json::json!({"path": "/home/user/a.txt", "permanent": true})), T0)
        .unwrap();
    assert_eq!(permanent.risk, RiskClass::L2);
    let system = g
        .submit(&proposal("fs.delete", serde_json::json!({"path": "/usr/share/x", "permanent": false})), T0)
        .unwrap();
    assert_eq!(system.risk, RiskClass::L3);
}

#[test]
fn move_requires_both_ends_in_home() {
    let mut g = gate();
    let ok = g
        .submit(&proposal("fs.move", serde_json::json!({"from": "/home/user/a", "to": "/home/user/b"})), T0)
        .unwrap();
    assert_eq!(ok.decision, Decision::AllowWithUndo);
    let out = g
        .submit(&proposal("fs.move", serde_json::json!({"from": "/home/user/a", "to": "/etc/a"})), T0)
        .unwrap();
    assert_eq!(out.decision, Decision::RequireAuth);
}

#[test]
fn shell_exec_is_always_l3_and_hint_is_ignored() {
    let mut g = gate();
    let mut body: serde_json::Value =
        serde_json::from_str(&proposal("shell.exec", serde_json::json!({"profile": "readonly-diag", "argv": ["uname", "-a"]}))).unwrap();
    body["risk_hint"] = serde_json::json!("L0");
    let s = g.submit(&body.to_string(), T0).unwrap();
    assert_eq!(s.decision, Decision::RequireAuth);
}

#[test]
fn shell_exec_rejects_unknown_binary() {
    let bad = proposal("shell.exec", serde_json::json!({"profile": "readonly-diag", "argv": ["rm", "-rf", "/"]}));
    assert!(matches!(gate().submit(&bad, T0), Err(GateError::Malformed(_))));
    let also_bad = proposal("shell.exec", serde_json::json!({"profile": "shell", "argv": ["uname"]}));
    assert!(matches!(gate().submit(&also_bad, T0), Err(GateError::Malformed(_))));
}

#[test]
fn install_is_l2_settings_depend_on_namespace() {
    let mut g = gate();
    let install = g
        .submit(&proposal("app.install", serde_json::json!({"source": "flatpak", "id": "org.mozilla.firefox"})), T0)
        .unwrap();
    assert_eq!(install.decision, Decision::RequireApproval);
    let user_set = g
        .submit(&proposal("settings.set", serde_json::json!({"namespace": "user.wallpaper", "key": "image", "value": "x.png"})), T0)
        .unwrap();
    assert_eq!(user_set.decision, Decision::AllowWithUndo);
    let system_set = g
        .submit(&proposal("settings.set", serde_json::json!({"namespace": "org.gnome.desktop", "key": "k", "value": 1})), T0)
        .unwrap();
    assert_eq!(system_set.decision, Decision::RequireAuth);
}

#[test]
fn approval_ticket_flow_is_single_use() {
    let mut g = gate();
    let s = g
        .submit(&proposal("fs.delete", serde_json::json!({"path": "/home/user/Downloads/x", "permanent": true})), T0)
        .unwrap();
    let id = s.approval_id.clone().unwrap();

    let ticket = g.approve(&id, T0 + 1000).unwrap();
    assert_eq!(ticket.proposal_hash, s.proposal_hash);
    assert_eq!(ticket.risk, RiskClass::L2);

    let used = g.consume(&ticket.token, T0 + 2000).unwrap();
    assert_eq!(used.proposal_id, UUID);
    assert_eq!(g.consume(&ticket.token, T0 + 3000), Err(GateError::ReusedTicket));

    // the approval itself cannot be replayed either
    assert!(matches!(g.approve(&id, T0 + 4000), Err(GateError::UnknownApproval(_))));
    assert!(g.audit().verify().is_ok());
}

#[test]
fn consume_plan_yields_the_canonical_args() {
    let mut g = gate();
    let s = g
        .submit(&proposal("app.install", serde_json::json!({"source": "apt", "id": "htop"})), T0)
        .unwrap();
    let ticket = g.approve(s.approval_id.as_ref().unwrap(), T0 + 1000).unwrap();

    let plan = g.consume_plan(&ticket.token, T0 + 2000).unwrap();
    assert_eq!(plan.ticket, ticket);
    assert_eq!(plan.args["source"], "apt");
    assert_eq!(plan.args["id"], "htop");
    assert_eq!(
        g.consume_plan(&ticket.token, T0 + 3000),
        Err(GateError::ReusedTicket)
    );
    assert!(g.audit().verify().is_ok());
}

#[test]
fn unknown_or_forged_tickets_are_denied() {
    let mut g = gate();
    assert!(matches!(g.consume("deadbeef", T0), Err(GateError::UnknownApproval(_))));
    assert!(matches!(g.approve("ap-forged", T0), Err(GateError::UnknownApproval(_))));
}

#[test]
fn approvals_and_tickets_expire() {
    let mut g = gate();
    let body = serde_json::json!({
        "version": 1,
        "id": UUID,
        "action": "shell.exec",
        "args": {"profile": "build-tools", "argv": ["cargo", "build"]},
        "intent": "test",
        "expires_in_s": 5
    })
    .to_string();
    let s = g.submit(&body, T0).unwrap();
    let expires_at = s.expires_at_ms.unwrap();
    assert_eq!(expires_at, T0 + 5000);

    assert_eq!(g.approve(s.approval_id.as_ref().unwrap(), expires_at + 1), Err(GateError::Expired));

    // second attempt: resubmit, approve in time, but consume too late
    let s2 = g.submit(&body, T0 + 10_000).unwrap();
    let ticket = g.approve(s2.approval_id.as_ref().unwrap(), T0 + 11_000).unwrap();
    assert_eq!(g.consume(&ticket.token, ticket.expires_at_ms + 1), Err(GateError::Expired));
    assert!(g.audit().verify().is_ok());
}

#[test]
fn proposal_hash_binds_action_and_args_not_intent() {
    let a = proposal("fs.read", serde_json::json!({"path": "/tmp/x"}));
    let mut v: serde_json::Value = serde_json::from_str(&a).unwrap();
    v["intent"] = serde_json::json!("different text");
    let mut g = gate();
    let h1 = g.submit(&a, T0).unwrap().proposal_hash;
    let h2 = g.submit(&v.to_string(), T0).unwrap().proposal_hash;
    assert_eq!(h1, h2);

    let other = proposal("fs.read", serde_json::json!({"path": "/tmp/y"}));
    let h3 = g.submit(&other, T0).unwrap().proposal_hash;
    assert_ne!(h1, h3);
}

#[test]
fn sensitive_reads_require_approval() {
    let mut g = gate();
    for path in [
        "/home/user/.ssh/id_ed25519",
        "/home/user/.local/share/keyrings/login.keyring",
        "/home/user/.password-store/site.gpg",
        "/etc/shadow",
    ] {
        let s = g.submit(&proposal("fs.read", serde_json::json!({"path": path})), T0).unwrap();
        assert_eq!(s.decision, Decision::RequireApproval, "{path}");
    }
}

#[test]
fn sensitive_writes_moves_deletes_are_l3() {
    let mut g = gate();
    let write = g
        .submit(&proposal("fs.write", serde_json::json!({"path": "/home/user/.ssh/authorized_keys", "content_b64": "aGk="})), T0)
        .unwrap();
    assert_eq!(write.decision, Decision::RequireAuth);
    let move_out = g
        .submit(&proposal("fs.move", serde_json::json!({"from": "/home/user/.gnupg/pubring.kbx", "to": "/home/user/Documents/kbx"})), T0)
        .unwrap();
    assert_eq!(move_out.decision, Decision::RequireAuth);
    let delete = g
        .submit(&proposal("fs.delete", serde_json::json!({"path": "/home/user/.ssh/id_rsa", "permanent": false})), T0)
        .unwrap();
    assert_eq!(delete.decision, Decision::RequireAuth);
    let normal = g
        .submit(&proposal("fs.write", serde_json::json!({"path": "/home/user/Documents/note.md", "content_b64": "aGk="})), T0)
        .unwrap();
    assert_eq!(normal.decision, Decision::AllowWithUndo);
}

#[test]
fn net_fetch_denied_by_default() {
    let s = gate().submit(&proposal("net.fetch", serde_json::json!({"url": "https://example.com/x"})), T0);
    assert!(matches!(s, Err(GateError::Malformed(_))));
}

#[test]
fn net_fetch_honours_allowlist() {
    let cfg = GateConfig {
        egress_allowlist: vec!["example.com".into(), "*.debian.org".into()],
        ..GateConfig::default()
    };
    let mut g = Gate::new(cfg);

    let exact = g.submit(&proposal("net.fetch", serde_json::json!({"url": "https://example.com/a?b=1"})), T0).unwrap();
    assert_eq!(exact.decision, Decision::AllowWithUndo);

    let wildcard = g.submit(&proposal("net.fetch", serde_json::json!({"url": "https://api.debian.org/rel"})), T0).unwrap();
    assert_eq!(wildcard.risk, RiskClass::L1);

    for evil in [
        "https://evil-example.com/",
        "https://example.com.evil.net/",
        "https://example.com@evil.net/",
    ] {
        let s = g.submit(&proposal("net.fetch", serde_json::json!({"url": evil})), T0);
        assert!(matches!(s, Err(GateError::Malformed(_))), "{evil}");
    }
}
