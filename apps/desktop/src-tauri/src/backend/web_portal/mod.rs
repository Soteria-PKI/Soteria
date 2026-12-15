//! Calls to Soteria's web portal (`apps/web/backend`, plan 011).
//! [`WebPortalClient`] calls its `/api/desktop` routes with address and key of
//! shop settings; Tauri commands in `web_portal_commands.rs` expose it to
//! frontend. `service_push.rs` sends services after their local changes;
//! `appointment_sync.rs` pulls web appointments.

mod appointment_sync;
mod service_push;
mod web_portal_client;
pub mod web_portal_commands;

pub use appointment_sync::*;
pub use service_push::*;
pub use web_portal_client::*;

/// Address of a port that was free a moment ago: each call to it fails.
#[cfg(test)]
fn closed_port_address() -> String {
  let port = std::net::TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .port();
  format!("http://127.0.0.1:{port}")
}
