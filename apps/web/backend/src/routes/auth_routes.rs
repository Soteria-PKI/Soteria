use axum::{
  Json, Router,
  extract::State,
  http::StatusCode,
  routing::{get, post},
};
use axum_extra::extract::CookieJar;

use crate::{
  app_state::AppState,
  auth::{CurrentStaff, LoginCredentials, SESSION_COOKIE_NAME, SessionStore},
  error::ApiError,
  staff::StaffAccount,
};

/// `/api/auth`: logging staff in and out of the web portal.
pub struct AuthRoutes;

impl AuthRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/login", post(Self::login))
      .route("/logout", post(Self::logout))
      .route("/me", get(Self::me))
  }

  /// `POST /login`: checks the credentials and sets the session cookie.
  ///
  /// # Errors
  ///
  /// - The same as
  ///   [`StaffDirectory::verify_credentials`](crate::staff::StaffDirectory::verify_credentials).
  /// - The same as [`SessionStore::create`].
  async fn login(
    State(state): State<AppState>,
    cookies: CookieJar,
    Json(credentials): Json<LoginCredentials>,
  ) -> Result<(CookieJar, Json<StaffAccount>), ApiError> {
    let account = state
      .staff()
      .verify_credentials(&credentials.username, &credentials.password)
      .await?;
    let token = state.sessions().create(account.id).await?;

    let cookie = SessionStore::cookie(token, state.is_cookie_secure);
    Ok((cookies.add(cookie), Json(account)))
  }

  /// `POST /logout`: ends the session, if there is one.
  ///
  /// # Errors
  ///
  /// The same as [`SessionStore::delete`].
  async fn logout(
    State(state): State<AppState>,
    cookies: CookieJar,
  ) -> Result<(CookieJar, StatusCode), ApiError> {
    if let Some(cookie) = cookies.get(SESSION_COOKIE_NAME) {
      state.sessions().delete(cookie.value()).await?;
    }

    Ok((
      cookies.remove(SessionStore::removal_cookie()),
      StatusCode::NO_CONTENT,
    ))
  }

  /// `GET /me`: the logged-in staff member, used by the portal at startup.
  async fn me(current_staff: CurrentStaff) -> Json<StaffAccount> {
    Json(current_staff.account)
  }
}
