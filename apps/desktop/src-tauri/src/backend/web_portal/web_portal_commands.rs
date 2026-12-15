//! Tauri commands exposing [`WebPortalClient`] to desktop frontend. A
//! client is made at each call from address and key of shop settings.

use super::WebPortalClient;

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
