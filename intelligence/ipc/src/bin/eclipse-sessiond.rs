//! eclipse-sessiond — serves `org.eclipse.Gate1` and
//! `org.eclipse.Intelligenced1` on the session bus (per-user, no root).
//!
//! The model comes from an OpenAI-compatible endpoint (BYO key, O-1):
//!   ECLIPSE_MODEL_ENDPOINT  full chat-completions URL
//!   ECLIPSE_MODEL_NAME      model id
//!   ECLIPSE_MODEL_KEY       API key

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eclipse_gate::risk::GateConfig;
use eclipse_gate::Gate;
use eclipse_intelligenced::provider::{OpenAiCompatConfig, OpenAiCompatProvider};
use eclipse_ipc::{bus, Agent, DynProvider};

fn env(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("{name} is not set"))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis() as u64
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = OpenAiCompatConfig::new(
        env("ECLIPSE_MODEL_ENDPOINT")?,
        env("ECLIPSE_MODEL_NAME")?,
        env("ECLIPSE_MODEL_KEY")?,
    );
    let agent = Agent::new(
        Gate::new(GateConfig::default()),
        DynProvider(Box::new(OpenAiCompatProvider::new(cfg))),
        Box::new(now_ms),
    );

    let conn = zbus::Connection::session().await?;
    bus::serve(&conn, agent).await?;
    eprintln!(
        "eclipse-sessiond: serving {} and {} on the session bus",
        bus::GATE_NAME,
        bus::INTELLIGENCED_NAME
    );
    std::future::pending::<()>().await;
    Ok(())
}
