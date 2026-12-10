//! PackageKit backend tests against a mock PackageKit service on a private
//! dbus-daemon. Skipped (not failed) on hosts without dbus-daemon; CI
//! installs it.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use eclipse_executor::{Backend, PkgBackend};
use eclipse_gate::proposal::Action;
use eclipse_gate::risk::GateConfig;
use eclipse_gate::Gate;
use zbus::object_server::SignalEmitter;

const T0: u64 = 1_000_000;
const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";
const TX_PATH: &str = "/org/freedesktop/PackageKit/tx1";

struct Bus {
    child: Child,
    addr: String,
}

impl Bus {
    fn start() -> Option<Bus> {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut addr = String::new();
        BufReader::new(child.stdout.take()?).read_line(&mut addr).ok()?;
        let addr = addr.trim().to_string();
        if addr.is_empty() {
            let _ = child.kill();
            return None;
        }
        Some(Bus { child, addr })
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn known_id(name: &str) -> Option<&'static str> {
    match name {
        "htop" => Some("htop;3.3.0;amd64;debian"),
        "nano" => Some("nano;7.2;amd64;debian"),
        "bad-pkg" => Some("bad-pkg;1.0;amd64;debian"),
        _ => None,
    }
}

struct MockPk;

#[zbus::interface(name = "org.freedesktop.PackageKit")]
impl MockPk {
    async fn create_transaction(&self) -> zbus::zvariant::OwnedObjectPath {
        zbus::zvariant::ObjectPath::try_from(TX_PATH)
            .unwrap()
            .into()
    }

    #[zbus(property)]
    fn version_major(&self) -> u32 {
        1
    }
}

struct MockTx;

#[zbus::interface(name = "org.freedesktop.PackageKit.Transaction")]
impl MockTx {
    #[zbus(signal)]
    async fn package(
        emitter: &SignalEmitter<'_>,
        id: &str,
        summary: &str,
        license: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn finished(emitter: &SignalEmitter<'_>, exit: &str, runtime: u32) -> zbus::Result<()>;

    async fn resolve(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        _flags: u32,
        _filters: u64,
        names: Vec<String>,
    ) -> zbus::fdo::Result<()> {
        let mut all_known = true;
        for name in &names {
            match known_id(name) {
                Some(id) => Self::package(&emitter, id, "", "").await?,
                None => all_known = false,
            }
        }
        let exit = if all_known { "success" } else { "not-found" };
        Self::finished(&emitter, exit, 0).await.map_err(zbus::fdo::Error::ZBus)
    }

    async fn install_packages(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        _flags: u32,
        ids: Vec<String>,
    ) -> zbus::fdo::Result<()> {
        let exit = if ids.iter().any(|i| i.starts_with("bad-pkg")) {
            "failed"
        } else {
            "success"
        };
        Self::finished(&emitter, exit, 0).await.map_err(zbus::fdo::Error::ZBus)
    }

    async fn remove_packages(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        _flags: u32,
        _ids: Vec<String>,
        _allow_deps: bool,
        _autoremove: bool,
    ) -> zbus::fdo::Result<()> {
        Self::finished(&emitter, "success", 0)
            .await
            .map_err(zbus::fdo::Error::ZBus)
    }
}

async fn start_mock(addr: &str) -> Option<zbus::Connection> {
    let conn = zbus::connection::Builder::address(addr)
        .ok()?
        .build()
        .await
        .ok()?;
    conn.object_server()
        .at("/org/freedesktop/PackageKit", MockPk)
        .await
        .ok()?;
    conn.object_server().at(TX_PATH, MockTx).await.ok()?;
    conn.request_name("org.freedesktop.PackageKit").await.ok()?;
    Some(conn)
}

/// Starts a private bus plus the mock service on a background runtime; the
/// blocking backend then talks to it from the test thread.
fn pkg_env() -> Option<(Bus, PkgBackend)> {
    let bus = Bus::start()?;
    let addr = bus.addr.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async move {
            if start_mock(&addr).await.is_none() {
                let _ = tx.send(false);
                return;
            }
            let _ = tx.send(true);
            std::future::pending::<()>().await;
        });
    });
    if !rx.recv_timeout(Duration::from_secs(10)).ok()? {
        return None;
    }
    let backend = PkgBackend::at_address(&bus.addr).ok()?;
    Some((bus, backend))
}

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

#[test]
fn install_resolves_then_installs_and_reports_the_id() {
    let Some((_bus, mut backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let args = serde_json::json!({"source": "apt", "id": "htop"});
    let out = backend.run(Action::AppInstall, &args).unwrap();
    assert_eq!(out, "installed htop;3.3.0;amd64;debian");
}

#[test]
fn remove_resolves_and_removes() {
    let Some((_bus, mut backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let args = serde_json::json!({"id": "nano"});
    let out = backend.run(Action::AppRemove, &args).unwrap();
    assert_eq!(out, "removed nano;7.2;amd64;debian");
}

#[test]
fn unknown_package_fails_closed_before_install() {
    let Some((_bus, mut backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let args = serde_json::json!({"source": "apt", "id": "ghost"});
    let err = backend.run(Action::AppInstall, &args).unwrap_err();
    assert!(err.to_string().contains("not-found"), "{err}");
}

#[test]
fn failed_transaction_is_reported() {
    let Some((_bus, mut backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let args = serde_json::json!({"source": "apt", "id": "bad-pkg"});
    let err = backend.run(Action::AppInstall, &args).unwrap_err();
    assert!(err.to_string().contains("InstallPackages"), "{err}");
    assert!(err.to_string().contains("failed"), "{err}");
}

#[test]
fn flatpak_is_refused_until_a_backend_exists() {
    let Some((_bus, mut backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let args = serde_json::json!({"source": "flatpak", "id": "org.gimp.GIMP"});
    let err = backend.run(Action::AppInstall, &args).unwrap_err();
    assert!(err.to_string().contains("flatpak"), "{err}");
}

#[test]
fn other_actions_have_no_package_backend() {
    let Some((_bus, mut backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let err = backend.run(Action::FsWrite, &serde_json::json!({})).unwrap_err();
    assert!(err.to_string().contains("no package backend"), "{err}");
}

/// Full chain: L2 proposal approved at the gate, ticket consumed once, the
/// mock PackageKit install runs, the audit records the outcome.
#[test]
fn approved_l2_install_runs_through_the_executor() {
    let Some((_bus, backend)) = pkg_env() else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let mut gate = Gate::new(GateConfig {
        home_root: "/home/tester".into(),
        read_roots: vec![],
        egress_allowlist: vec![],
    });
    let body = proposal("app.install", serde_json::json!({"source": "apt", "id": "htop"}));
    let sub = gate.submit(&body, T0).unwrap();
    let approval_id = sub.approval_id.clone().expect("L2 approval");
    let token = gate.approve(&approval_id, T0 + 1).unwrap().token;

    let mut ex = eclipse_executor::Executor::new(gate, backend);
    let report = ex.execute(&token, T0 + 2000).unwrap();
    assert_eq!(report.outcome, "installed htop;3.3.0;amd64;debian");
    assert!(matches!(
        ex.execute(&token, T0 + 3000),
        Err(eclipse_executor::ExecError::Gate(
            eclipse_gate::GateError::ReusedTicket
        ))
    ));
}
