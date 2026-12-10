//! eclipse-ipc — the session-agent core behind the D-Bus surfaces.
//!
//! One agent owns the gate and the planner session; the D-Bus layer
//! (`bus` on Unix) only marshals strings. `execute` is deliberately absent:
//! there is no privileged executor yet, so it fails closed.

pub mod agent;
pub mod bus;
pub mod json;

pub use agent::{Agent, DynProvider, IpcError};
