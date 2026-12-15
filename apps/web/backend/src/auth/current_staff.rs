use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::CookieJar;

use super::SESSION_COOKIE_NAME;
use crate::{app_state::AppState, error::ApiError, staff::StaffAccount};

/// The staff member calling a route, found from the session cookie. Taking it
/// as a handler argument makes the route require a login.
#[derive(Debug, Clone)]
pub struct CurrentStaff {
  pub account: StaffAccount,
}

impl CurrentStaff {
  /// # Errors
  ///
  /// [`ApiError::Forbidden`] when the staff member is an internal user.
  pub fn require_administrator(&self) -> Result<(), ApiError> {
    if !self.account.is_administrator() {
      return Err(ApiError::Forbidden);
    }

    Ok(())
  }
}

impl FromRequestParts<AppState> for CurrentStaff {
  type Rejection = ApiError;

  /// # Errors
  ///
  /// [`ApiError::Unauthenticated`] when there is no valid session.
  async fn from_request_parts(
    parts: &mut Parts,
    state: &AppState,
  ) -> Result<Self, Self::Rejection> {
    let cookies = CookieJar::from_headers(&parts.headers);

    let Some(token) = cookies
      .get(SESSION_COOKIE_NAME)
      .map(|cookie| cookie.value())
    else {
      return Err(ApiError::Unauthenticated);
    };

    let account = state
      .sessions()
      .find_staff(token)
      .await?
      .ok_or(ApiError::Unauthenticated)?;

    Ok(Self { account })
  }
}
