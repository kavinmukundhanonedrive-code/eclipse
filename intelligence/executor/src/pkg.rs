//! PackageKit backend (ADR-0006): apt install/remove through
//! `org.freedesktop.PackageKit` on the system bus. Polkit authorisation
//! happens inside PackageKit, so the re-auth prompt appears even though
//! this process stays unprivileged. Flatpak is refused until a backend
//! exists. Blocking calls: the bus runner must execute this off the async
//! runtime (dedicated thread); transactions are expected to end with
//! `Finished`, and a silent PackageKit would hang the caller — wiring must
//! add a watchdog before this becomes reachable.

use serde_json::Value;
use zbus::zvariant::OwnedObjectPath;

use crate::{Backend, BackendError};
use eclipse_gate::proposal::Action;

const PK_NAME: &str = "org.freedesktop.PackageKit";
const PK_PATH: &str = "/org/freedesktop/PackageKit";
const PK_IFACE: &str = "org.freedesktop.PackageKit";
const TX_IFACE: &str = "org.freedesktop.PackageKit.Transaction";

pub struct PkgBackend {
    conn: zbus::blocking::Connection,
}

impl PkgBackend {
    pub fn system() -> Result<Self, BackendError> {
        let conn =
            zbus::blocking::Connection::system().map_err(|e| BackendError(e.to_string()))?;
        Ok(Self { conn })
    }

    pub fn at_address(addr: &str) -> Result<Self, BackendError> {
        let conn = zbus::blocking::connection::Builder::address(addr)
            .map_err(|e| BackendError(e.to_string()))?
            .build()
            .map_err(|e| BackendError(e.to_string()))?;
        Ok(Self { conn })
    }

    fn transaction(&self) -> Result<OwnedObjectPath, BackendError> {
        let proxy = zbus::blocking::Proxy::new(&self.conn, PK_NAME, PK_PATH, PK_IFACE)
            .map_err(|e| BackendError(e.to_string()))?;
        let reply = proxy
            .call_method("CreateTransaction", &())
            .map_err(|e| BackendError(e.to_string()))?;
        reply
            .body()
            .deserialize::<OwnedObjectPath>()
            .map_err(|e| BackendError(e.to_string()))
    }

    /// Calls a transaction method and waits for `Finished`, returning the
    /// first `Package` id when `collect_package` is set.
    fn run_to_finished(
        &self,
        tx: &OwnedObjectPath,
        method: &str,
        call: impl FnOnce(&zbus::blocking::Proxy<'_>) -> zbus::Result<zbus::Message>,
        collect_package: bool,
    ) -> Result<Option<String>, BackendError> {
        let proxy = zbus::blocking::Proxy::new(&self.conn, PK_NAME, tx.as_str(), TX_IFACE)
            .map_err(|e| BackendError(e.to_string()))?;
        let signals = proxy
            .receive_all_signals()
            .map_err(|e| BackendError(e.to_string()))?;
        call(&proxy).map_err(|e| BackendError(e.to_string()))?;

        let mut package = None;
        for msg in signals {
            match msg.header().member().map(|m| m.as_str()) {
                Some("Package") if collect_package && package.is_none() => {
                    let (id, _, _) = msg
                        .body()
                        .deserialize::<(String, String, String)>()
                        .map_err(|e| BackendError(e.to_string()))?;
                    package = Some(id);
                }
                Some("Finished") => {
                    let (exit, _) = msg
                        .body()
                        .deserialize::<(String, u32)>()
                        .map_err(|e| BackendError(e.to_string()))?;
                    return if exit == "success" {
                        Ok(package)
                    } else {
                        Err(BackendError(format!("{method}: packagekit finished with {exit}")))
                    };
                }
                _ => {}
            }
        }
        Err(BackendError(format!("{method}: signal stream ended without Finished")))
    }

    fn resolve(&self, tx: &OwnedObjectPath, name: &str) -> Result<String, BackendError> {
        let names = vec![name.to_string()];
        self.run_to_finished(
            tx,
            "Resolve",
            |p| p.call_method("Resolve", &(0u32, 0u64, names)),
            true,
        )?
        .ok_or_else(|| BackendError(format!("Resolve returned no package for {name}")))
    }
}

impl Backend for PkgBackend {
    fn run(&mut self, action: Action, args: &Value) -> Result<String, BackendError> {
        let name_of = |key: &str| -> Result<String, BackendError> {
            args.get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| BackendError(format!("missing arg {key}")))
        };
        match action {
            Action::AppInstall => {
                if name_of("source")? != "apt" {
                    return Err(BackendError("flatpak backend not implemented".into()));
                }
                let tx = self.transaction()?;
                let id = self.resolve(&tx, &name_of("id")?)?;
                let ids = vec![id.clone()];
                self.run_to_finished(
                    &tx,
                    "InstallPackages",
                    |p| p.call_method("InstallPackages", &(0u32, ids)),
                    false,
                )?;
                Ok(format!("installed {id}"))
            }
            Action::AppRemove => {
                let tx = self.transaction()?;
                let id = self.resolve(&tx, &name_of("id")?)?;
                let ids = vec![id.clone()];
                self.run_to_finished(
                    &tx,
                    "RemovePackages",
                    |p| p.call_method("RemovePackages", &(0u32, ids, false, false)),
                    false,
                )?;
                Ok(format!("removed {id}"))
            }
            other => Err(BackendError(format!(
                "no package backend for {}",
                other.as_str()
            ))),
        }
    }
}
