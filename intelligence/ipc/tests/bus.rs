//! End-to-end wire tests: a private dbus-daemon, our server, a zbus client.
//! Skipped (not failed) on hosts without dbus-daemon; CI installs it.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use eclipse_gate::risk::GateConfig;
use eclipse_gate::Gate;
use eclipse_intelligenced::provider::ScriptedProvider;
use eclipse_ipc::bus;
use eclipse_ipc::{Agent, DynProvider};
use futures_util::StreamExt;
use zbus::Proxy;

const T0: u64 = 1_000_000;
const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";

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

fn dyn_agent(replies: &[&str]) -> Agent<DynProvider> {
    Agent::new(
        Gate::new(GateConfig::default()),
        DynProvider(Box::new(ScriptedProvider::new(replies))),
        Box::new(|| T0),
    )
}

async fn start_pair(replies: &[&str]) -> Option<(Bus, zbus::Connection, zbus::Connection)> {
    let bus = Bus::start()?;
    let server = zbus::connection::Builder::address(bus.addr.as_str())
        .ok()?
        .build()
        .await
        .ok()?;
    bus::serve(&server, dyn_agent(replies)).await.ok()?;
    let client = zbus::connection::Builder::address(bus.addr.as_str())
        .ok()?
        .build()
        .await
        .ok()?;
    Some((bus, server, client))
}

async fn gate_proxy(client: &zbus::Connection) -> Proxy<'_> {
    Proxy::new(
        client,
        bus::GATE_NAME,
        bus::GATE_PATH,
        bus::GATE_IFACE,
    )
    .await
    .unwrap()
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

#[tokio::test(flavor = "multi_thread")]
async fn submit_approve_and_signal_round_trip() {
    let Some((_bus, _server, client)) = start_pair(&[]).await else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let gate = gate_proxy(&client).await;
    gate.call_method("RegisterApprovalBroker", &()).await.unwrap();
    let mut signals = gate.receive_signal("ApprovalRequested").await.unwrap();

    let call = proposal(
        "app.install",
        serde_json::json!({"source": "apt", "id": "htop"}),
    );
    let reply = gate.call_method("Submit", &(call,)).await.unwrap();
    let sub: serde_json::Value = serde_json::from_str(&reply.body().deserialize::<String>().unwrap()).unwrap();
    assert_eq!(sub["risk"], "L2");
    assert_eq!(sub["decision"], "require_approval");
    let approval_id = sub["approval_id"].as_str().unwrap().to_string();
    assert!(sub["approval_hash"].is_null() || sub["proposal_hash"].is_string());

    let msg = tokio::time::timeout(Duration::from_secs(10), signals.next())
        .await
        .expect("no ApprovalRequested signal")
        .expect("signal stream ended");
    let (sig_id, sig_risk, sig_exp): (String, String, u64) = msg.body().deserialize().unwrap();
    assert_eq!(sig_id, approval_id);
    assert_eq!(sig_risk, "L2");
    assert_eq!(sig_exp, sub["expires_at_ms"].as_u64().unwrap());

    let reply = gate
        .call_method("Approve", &(approval_id.clone(),))
        .await
        .unwrap();
    let ticket: serde_json::Value =
        serde_json::from_str(&reply.body().deserialize::<String>().unwrap()).unwrap();
    assert_eq!(ticket["risk"], "L2");
    assert!(ticket["token"].as_str().unwrap().len() >= 32);
}

#[tokio::test(flavor = "multi_thread")]
async fn approve_requires_the_registered_broker() {
    let Some((bus, _server, client)) = start_pair(&[]).await else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let broker = gate_proxy(&client).await;
    broker
        .call_method("RegisterApprovalBroker", &())
        .await
        .unwrap();

    let rogue_conn = zbus::connection::Builder::address(bus.addr.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    let rogue = gate_proxy(&rogue_conn).await;

    let err = rogue
        .call_method("RegisterApprovalBroker", &())
        .await
        .unwrap_err();
    assert_denied(err, "already registered");

    let call = proposal(
        "app.install",
        serde_json::json!({"source": "apt", "id": "htop"}),
    );
    let reply = rogue.call_method("Submit", &(call,)).await.unwrap();
    let sub: serde_json::Value =
        serde_json::from_str(&reply.body().deserialize::<String>().unwrap()).unwrap();
    let approval_id = sub["approval_id"].as_str().unwrap().to_string();

    let err = rogue
        .call_method("Approve", &(approval_id.clone(),))
        .await
        .unwrap_err();
    assert_denied(err, "approval broker");

    let reply = broker
        .call_method("Approve", &(approval_id,))
        .await
        .unwrap();
    let ticket: serde_json::Value =
        serde_json::from_str(&reply.body().deserialize::<String>().unwrap()).unwrap();
    assert!(ticket["token"].as_str().unwrap().len() >= 32);
}

#[tokio::test(flavor = "multi_thread")]
async fn approve_without_a_broker_is_denied() {
    let Some((_bus, _server, client)) = start_pair(&[]).await else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let gate = gate_proxy(&client).await;
    let call = proposal(
        "app.install",
        serde_json::json!({"source": "apt", "id": "htop"}),
    );
    let reply = gate.call_method("Submit", &(call,)).await.unwrap();
    let sub: serde_json::Value =
        serde_json::from_str(&reply.body().deserialize::<String>().unwrap()).unwrap();
    let approval_id = sub["approval_id"].as_str().unwrap().to_string();

    let err = gate
        .call_method("Approve", &(approval_id,))
        .await
        .unwrap_err();
    assert_denied(err, "no approval broker");
}

fn assert_denied(err: zbus::Error, needle: &str) {
    match err {
        zbus::Error::MethodError(name, msg, _) => {
            assert_eq!(name.as_str(), "org.eclipse.Gate1.Error.Denied");
            assert!(
                msg.as_deref().unwrap_or_default().contains(needle),
                "unexpected message: {msg:?}"
            );
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn execute_fails_closed_with_typed_error() {
    let Some((_bus, _server, client)) = start_pair(&[]).await else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let gate = gate_proxy(&client).await;
    let err = gate.call_method("Execute", &("any-ticket",)).await.unwrap_err();
    match err {
        zbus::Error::MethodError(name, _, _) => assert_eq!(
            name.as_str(),
            "org.eclipse.Gate1.Error.Denied",
            "execute must fail closed with a typed Denied error"
        ),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn turn_goes_through_the_gate() {
    let reply = serde_json::json!({
        "message": "Reading the log.",
        "proposals": [{
            "version": 1,
            "id": UUID,
            "action": "fs.read",
            "args": {"path": "/tmp/build.log"},
            "intent": "inspect"
        }]
    })
    .to_string();
    let Some((_bus, _server, client)) = start_pair(&[&reply]).await else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let intel = Proxy::new(
        &client,
        bus::INTELLIGENCED_NAME,
        bus::INTELLIGENCED_PATH,
        bus::INTELLIGENCED_IFACE,
    )
    .await
    .unwrap();
    let msg = intel
        .call_method("Turn", &("check the build log",))
        .await
        .unwrap();
    let turn: serde_json::Value =
        serde_json::from_str(&msg.body().deserialize::<String>().unwrap()).unwrap();
    assert_eq!(turn["message"], "Reading the log.");
    assert_eq!(turn["outcomes"][0]["kind"], "allowed");
    assert_eq!(turn["outcomes"][0]["risk"], "L0");
}

#[tokio::test(flavor = "multi_thread")]
async fn version_properties_are_introspectable() {
    let Some((_bus, _server, client)) = start_pair(&[]).await else {
        eprintln!("skipping: dbus-daemon unavailable");
        return;
    };
    let gate = gate_proxy(&client).await;
    let v: u32 = gate.get_property("Version").await.unwrap();
    assert_eq!(v, eclipse_gate::VERSION);
}
