//! Tauri commands exposing [`WebPortalClient`] to desktop frontend. A
//! client is made at each call from address and key of shop settings.

use super::{PortalService, WebPortalClient};
use crate::backend::db::tables::complete_service::open;

/// Checks an address and a key before they are saved ("Test connection" of
/// Web connection dialog).
///
/// # Errors
///
/// Fails when address or key is empty, or as
/// [`WebPortalClient::ping`].
#[tauri::command]
pub(crate) async fn test_web_connection(address: String, key: String) -> Result<(), String> {
  if address.trim().is_empty() || key.trim().is_empty() {
    return Err(String::from("Enter the web address and the key."));
  }

  WebPortalClient::new(&address, &key).ping().await
}

/// Services that can be requested from web portal, or `None` when web
/// portal is not set up.
///
/// # Errors
///
/// Fails when settings cannot be read, or as
/// [`WebPortalClient::list_services`].
#[tauri::command]
pub(crate) async fn list_portal_services() -> Result<Option<Vec<PortalService>>, String> {
  let Some(client) = WebPortalClient::from_database(&open()?)? else {
    return Ok(None);
  };

  client.list_services().await.map(Some)
}
