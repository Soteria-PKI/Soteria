//! Tauri commands exposing [`WebPortalClient`] to desktop frontend. A
//! client is made at each call from address and key of shop settings.

use super::{WebPortalClient, WebSyncStatus, sync};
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

/// Syncs with web portal (Appointments open, Refresh, Try again, Save of Web
/// connection dialog). A failure of web portal is in returned status, not an
/// error.
///
/// # Errors
///
/// Fails as [`sync`].
#[tauri::command]
pub(crate) async fn sync_web() -> Result<WebSyncStatus, String> {
  let mut connection = open()?;
  sync(&mut connection).await
}
