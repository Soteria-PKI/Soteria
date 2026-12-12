use axum::{extract::FromRequestParts, http::request::Parts};
use sha2::{Digest, Sha256};

use crate::{app_state::AppState, error::ApiError};

/// The header in which the desktop app sends
/// [`AppState::desktop_api_key`].
pub const API_KEY_HEADER: &str = "x-api-key";

/// Proof that the desktop app is calling a route. Taking it as a handler
/// argument makes the route require the API key.
#[derive(Debug, Clone, Copy)]
pub struct DesktopClient;

impl FromRequestParts<AppState> for DesktopClient {
  type Rejection = ApiError;

  /// # Errors
  ///
  /// [`ApiError::InvalidApiKey`] when the header is missing or wrong.
  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    let Some(api_key) = parts.headers.get(API_KEY_HEADER) else {
      return Err(ApiError::InvalidApiKey);
    };

    // Comparing hashes takes the same time however much of the key matches,
    // so the key can't be guessed one character at a time.
    let is_api_key_valid =
      Sha256::digest(api_key.as_bytes()) == Sha256::digest(state.desktop_api_key.as_bytes());
    if !is_api_key_valid {
      return Err(ApiError::InvalidApiKey);
    }

    Ok(Self)
  }
}
