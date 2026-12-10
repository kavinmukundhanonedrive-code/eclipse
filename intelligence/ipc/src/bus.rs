//! D-Bus surfaces (ADR-0003/0004). Interfaces are async; the agent is a
//! process-local `Mutex`, held only for synchronous gate work, never across
//! an await.

use std::sync::{Arc, Mutex};

use zbus::object_server::SignalEmitter;

use crate::json;
use crate::{Agent, DynProvider, IpcError};

pub const GATE_NAME: &str = "org.eclipse.Gate1";
pub const GATE_PATH: &str = "/org/eclipse/Gate";
pub const GATE_IFACE: &str = "org.eclipse.Gate1";
pub const INTELLIGENCED_NAME: &str = "org.eclipse.Intelligenced1";
pub const INTELLIGENCED_PATH: &str = "/org/eclipse/Intelligenced";
pub const INTELLIGENCED_IFACE: &str = "org.eclipse.Intelligenced1";

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.eclipse.Gate1.Error")]
pub enum Gate1Error {
    #[zbus(error)]
    Zbus(zbus::Error),
    Malformed(String),
    Expired,
    Denied(String),
    Audit(String),
}

fn gate_err(e: IpcError) -> Gate1Error {
    match e {
        IpcError::Malformed(m) => Gate1Error::Malformed(m),
        IpcError::Expired => Gate1Error::Expired,
        IpcError::Denied(m) => Gate1Error::Denied(m),
        IpcError::Audit(m) => Gate1Error::Audit(m),
        IpcError::Provider(m) | IpcError::Protocol(m) => Gate1Error::Denied(m),
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.eclipse.Intelligenced1.Error")]
pub enum Intelligenced1Error {
    #[zbus(error)]
    Zbus(zbus::Error),
    Provider(String),
    Protocol(String),
    Gate(String),
}

fn intel_err(e: IpcError) -> Intelligenced1Error {
    match e {
        IpcError::Provider(m) => Intelligenced1Error::Provider(m),
        IpcError::Protocol(m) => Intelligenced1Error::Protocol(m),
        other => Intelligenced1Error::Gate(other.to_string()),
    }
}

pub struct Gate1Service {
    agent: Arc<Mutex<Agent<DynProvider>>>,
    conn: zbus::Connection,
    broker: Arc<Mutex<Option<String>>>,
}

impl Gate1Service {
    pub fn new(agent: Arc<Mutex<Agent<DynProvider>>>, conn: zbus::Connection) -> Self {
        Self {
            agent,
            conn,
            broker: Arc::new(Mutex::new(None)),
        }
    }

    fn broker_name(&self) -> Option<String> {
        self.broker.lock().unwrap().clone()
    }
}

fn caller(hdr: &zbus::message::Header<'_>) -> Result<String, Gate1Error> {
    hdr.sender()
        .map(|s| s.to_string())
        .ok_or_else(|| Gate1Error::Denied("caller has no unique bus name".into()))
}

#[zbus::interface(name = "org.eclipse.Gate1")]
impl Gate1Service {
    /// Claims the approval broker role (ADR-0006 point 8). Only the registered
    /// broker receives `ApprovalRequested` and may call `Approve`.
    async fn register_approval_broker(
        &self,
        #[zbus(header)] hdr: zbus::message::Header<'_>,
    ) -> Result<(), Gate1Error> {
        let who = caller(&hdr)?;
        let mut broker = self.broker.lock().unwrap();
        match broker.as_deref() {
            None => {
                *broker = Some(who);
                Ok(())
            }
            Some(existing) if existing == who => Ok(()),
            Some(_) => Err(Gate1Error::Denied(
                "an approval broker is already registered".into(),
            )),
        }
    }

    async fn submit(&self, proposal: String) -> Result<String, Gate1Error> {
        let sub = {
            let mut agent = self.agent.lock().unwrap();
            agent.submit(&proposal).map_err(gate_err)?
        };
        if let (Some(id), Some(exp)) = (&sub.approval_id, sub.expires_at_ms) {
            if let Some(broker) = self.broker_name() {
                self.conn
                    .emit_signal(
                        Some(broker.as_str()),
                        GATE_PATH,
                        GATE_IFACE,
                        "ApprovalRequested",
                        &(id.as_str(), sub.risk.as_str(), exp),
                    )
                    .await
                    .map_err(Gate1Error::Zbus)?;
            }
        }
        Ok(json::submission(&sub))
    }

    async fn approve(
        &self,
        #[zbus(header)] hdr: zbus::message::Header<'_>,
        approval_id: String,
    ) -> Result<String, Gate1Error> {
        let who = caller(&hdr)?;
        match self.broker_name() {
            None => {
                return Err(Gate1Error::Denied(
                    "no approval broker registered; refusing to approve".into(),
                ))
            }
            Some(broker) if broker == who => {}
            Some(_) => {
                return Err(Gate1Error::Denied(
                    "only the registered approval broker may approve".into(),
                ))
            }
        }
        let ticket = {
            let mut agent = self.agent.lock().unwrap();
            agent.approve(&approval_id).map_err(gate_err)?
        };
        Ok(json::ticket(&ticket))
    }

    async fn execute(&self, ticket: String) -> Result<String, Gate1Error> {
        let mut agent = self.agent.lock().unwrap();
        agent.execute(&ticket).map_err(gate_err)?;
        Ok("{}".into())
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        eclipse_gate::VERSION
    }

    #[zbus(signal)]
    async fn approval_requested(
        emitter: &SignalEmitter<'_>,
        approval_id: &str,
        risk: &str,
        expires_at_ms: u64,
    ) -> zbus::Result<()>;
}

pub struct Intelligenced1Service {
    agent: Arc<Mutex<Agent<DynProvider>>>,
}

impl Intelligenced1Service {
    pub fn new(agent: Arc<Mutex<Agent<DynProvider>>>) -> Self {
        Self { agent }
    }
}

#[zbus::interface(name = "org.eclipse.Intelligenced1")]
impl Intelligenced1Service {
    async fn turn(&self, user_text: String) -> Result<String, Intelligenced1Error> {
        let outcome = {
            let mut agent = self.agent.lock().unwrap();
            agent.turn(&user_text).map_err(intel_err)?
        };
        Ok(json::turn(&outcome))
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        eclipse_gate::VERSION
    }
}

/// Serves both interfaces on one connection, sharing one agent (and audit).
pub async fn serve(conn: &zbus::Connection, agent: Agent<DynProvider>) -> zbus::Result<()> {
    let agent = Arc::new(Mutex::new(agent));
    let gate = Gate1Service::new(Arc::clone(&agent), conn.clone());
    let intel = Intelligenced1Service::new(agent);
    conn.object_server().at(GATE_PATH, gate).await?;
    conn.object_server().at(INTELLIGENCED_PATH, intel).await?;
    conn.request_name(GATE_NAME).await?;
    conn.request_name(INTELLIGENCED_NAME).await?;
    Ok(())
}
