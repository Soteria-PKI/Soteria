//! Calls to Soteria's web portal (`apps/web/backend`, plan 011).
//! [`WebPortalClient`] calls its `/api/desktop` routes with address and key of
//! shop settings; Tauri commands in `web_portal_commands.rs` expose it to
//! frontend.

mod portal_service;
mod web_portal_client;
pub mod web_portal_commands;

pub use portal_service::*;
pub use web_portal_client::*;
