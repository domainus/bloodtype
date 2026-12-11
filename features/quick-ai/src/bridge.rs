//! Plugins' `MCP.Call(server, tool, args)`: one MCP tool, called with no model through the
//! OpenCode service Quick AI uses (`rycast_ai::bridge`). OpenCode holds the connections and the
//! sign-ins; Rycast only names the tool. Saved Code Mode programs ([`crate::saved`]) run on it.

use std::sync::{Arc, Mutex, PoisonError};

use rycast_ai::bridge::{self, CallError};
use rycast_ai::http::Server;
use rycast_plugin_runtime::{Call, Data};

use crate::QuickAiHost;
use crate::machine::Service;

/// The OpenCode session tool calls run in, made on the first call and kept for the run.
#[derive(Default)]
pub enum CallSession {
    #[default]
    None,
    Made(String),
}

/// Shared with the workers that make calls.
pub type Shared = Arc<Mutex<CallSession>>;

/// The blocking work of one `MCP.Call`, for the service worker to run.
pub fn job(h: &dyn QuickAiHost, call: &Call) -> Box<dyn FnOnce() -> Result<Data, String> + Send> {
    let arg = |i: usize| call.args.get(i).and_then(Data::as_str).unwrap_or_default().to_owned();
    let (namespace, tool) = (rycast_ai::servers::namespace(&arg(0)), arg(1));
    let args = match call.args.get(2).map(Data::to_json) {
        Some(v @ serde_json::Value::Object(_)) => v,
        _ => serde_json::json!({}),
    };
    let server = match &h.quick_ai().m.service {
        Service::Ready(server) => Some(server.clone()),
        _ => None,
    };
    let directory = crate::workers::workspace(h).to_string_lossy().into_owned();
    let session = h.quick_ai().calls.clone();
    Box::new(move || {
        let server = match server {
            Some(server) => server,
            None => rycast_ai::service::ensure(&rycast_platform::OpenCodeEnv::resolve()).map_err(|e| e.message())?,
        };
        call_tool(&server, &directory, &session, &namespace, &tool, &args).map(|v| Data::from_json(&v))
    })
}

/// Calls the tool in the kept session, making one first (or again, when OpenCode lost it).
fn call_tool(server: &Server, directory: &str, session: &Shared, namespace: &str, tool: &str, args: &serde_json::Value) -> Result<serde_json::Value, String> {
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    bridge::install(std::path::Path::new(directory)).map_err(|e| format!("can't write Rycast's MCP bridge for OpenCode: {e}"))?;
    for _ in 0..2 {
        let id = kept(server, directory, session)?;
        match bridge::call(server, directory, &id, namespace, tool, args) {
            Ok(v) => return Ok(v),
            Err(CallError::NoSession) => *session.lock().unwrap_or_else(PoisonError::into_inner) = CallSession::None,
            Err(e) => return Err(format!("{namespace}.{tool}: {e}")),
        }
    }
    Err(format!("{namespace}.{tool}: OpenCode keeps losing Rycast's session"))
}

fn kept(server: &Server, directory: &str, session: &Shared) -> Result<String, String> {
    let mut slot = session.lock().unwrap_or_else(PoisonError::into_inner);
    match &*slot {
        CallSession::Made(id) => Ok(id.clone()),
        CallSession::None => {
            let id = bridge::session(server, directory)?;
            *slot = CallSession::Made(id.clone());
            Ok(id)
        }
    }
}
