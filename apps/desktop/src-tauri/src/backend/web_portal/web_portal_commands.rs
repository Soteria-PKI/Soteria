//! Tauri commands exposing [`WebPortalClient`] to the desktop frontend. The client is created once
//! in `lib.rs` and kept as Tauri state.

use tauri::State;

use super::{PortalAppointmentRequest, PortalAppointmentResult, PortalService, WebPortalClient};

/// The services that can be requested from the web portal.
///
/// # Errors
///
/// The same as [`WebPortalClient::list_services`].
#[tauri::command]
pub(crate) async fn list_portal_services(
  client: State<'_, WebPortalClient>,
) -> Result<Vec<PortalService>, String> {
  client.list_services().await
}

/// Sends an appointment request to the web portal, where staff will approve or reject it.
///
/// # Errors
///
/// The same as [`WebPortalClient::request_appointment`].
#[tauri::command]
pub(crate) async fn request_portal_appointment(
  client: State<'_, WebPortalClient>,
  request: PortalAppointmentRequest,
) -> Result<PortalAppointmentResult, String> {
  client.request_appointment(&request).await
}

/// Where an appointment request is at in the web portal.
///
/// # Errors
///
/// The same as [`WebPortalClient::appointment_status`].
#[tauri::command]
pub(crate) async fn read_portal_appointment_status(
  client: State<'_, WebPortalClient>,
  appointment_number: String,
) -> Result<PortalAppointmentResult, String> {
  client.appointment_status(&appointment_number).await
}
