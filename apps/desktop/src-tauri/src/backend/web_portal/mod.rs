//! Requesting appointments from Soteria's web portal (`apps/web/backend`), where staff approve or
//! reject them. [`WebPortalClient`] calls its `/api/desktop` routes; the Tauri commands in
//! `web_portal_commands.rs` expose it to the frontend.

mod portal_appointment_request;
mod portal_appointment_result;
mod portal_appointment_status;
mod portal_customer_details;
mod portal_service;
mod web_portal_client;
pub mod web_portal_commands;

pub use portal_appointment_request::*;
pub use portal_appointment_result::*;
pub use portal_appointment_status::*;
pub use portal_customer_details::*;
pub use portal_service::*;
pub use web_portal_client::*;
