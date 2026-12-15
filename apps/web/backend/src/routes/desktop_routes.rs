use axum::{
  Json, Router,
  extract::{Path, State},
  http::StatusCode,
  routing::{get, post},
};

use crate::{
  app_state::AppState,
  appointments::{AppointmentRequest, AppointmentRequestResult},
  auth::DesktopClient,
  error::ApiError,
  services::Service,
};

/// `/api/desktop`: what the desktop app calls, with its API key, to request
/// appointments and follow up on them.
pub struct DesktopRoutes;

impl DesktopRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/services", get(Self::services))
      .route("/appointments", post(Self::request_appointment))
      .route("/appointments/{appointment_number}", get(Self::appointment))
  }

  /// `GET /services`: the services that can be requested.
  ///
  /// # Errors
  ///
  /// - [`ApiError::InvalidApiKey`] when the API key is missing or wrong.
  /// - The same as
  ///   [`ServiceCatalogue::list`](crate::services::ServiceCatalogue::list).
  async fn services(
    State(state): State<AppState>,
    _desktop_client: DesktopClient,
  ) -> Result<Json<Vec<Service>>, ApiError> {
    let services = state.services().list(false).await?;

    Ok(Json(services))
  }

  /// `POST /appointments` with an [`AppointmentRequest`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::InvalidApiKey`] when the API key is missing or wrong.
  /// - The same as
  ///   [`AppointmentScheduler::request`](crate::appointments::AppointmentScheduler::request).
  async fn request_appointment(
    State(state): State<AppState>,
    _desktop_client: DesktopClient,
    Json(request): Json<AppointmentRequest>,
  ) -> Result<(StatusCode, Json<AppointmentRequestResult>), ApiError> {
    let result = state.scheduler().request(&request).await?;

    Ok((StatusCode::CREATED, Json(result)))
  }

  /// `GET /appointments/{appointment_number}`: where a request is at.
  ///
  /// # Errors
  ///
  /// - [`ApiError::InvalidApiKey`] when the API key is missing or wrong.
  /// - The same as
  ///   [`AppointmentScheduler::find_by_number`](crate::appointments::AppointmentScheduler::find_by_number).
  async fn appointment(
    State(state): State<AppState>,
    _desktop_client: DesktopClient,
    Path(appointment_number): Path<String>,
  ) -> Result<Json<AppointmentRequestResult>, ApiError> {
    let result = state
      .scheduler()
      .find_by_number(&appointment_number)
      .await?;

    Ok(Json(result))
  }
}

#[cfg(test)]
mod tests {
  use axum::{body::Body, http::Request};
  use sqlx::PgPool;
  use tower::ServiceExt;

  use crate::{auth::API_KEY_HEADER, routes::ApiRouter, test_support::TestData};

  #[sqlx::test]
  async fn requires_the_api_key(pool: PgPool) {
    let router = ApiRouter::build(TestData::app_state(pool));
    let without_key = Request::get("/api/desktop/services")
      .body(Body::empty())
      .unwrap();
    let with_wrong_key = Request::get("/api/desktop/services")
      .header(API_KEY_HEADER, "wrong key")
      .body(Body::empty())
      .unwrap();
    let with_key = Request::get("/api/desktop/services")
      .header(API_KEY_HEADER, TestData::DESKTOP_API_KEY)
      .body(Body::empty())
      .unwrap();

    let without_key_status = router.clone().oneshot(without_key).await.unwrap().status();
    let with_wrong_key_status = router
      .clone()
      .oneshot(with_wrong_key)
      .await
      .unwrap()
      .status();
    let with_key_status = router.oneshot(with_key).await.unwrap().status();

    assert_eq!(without_key_status, 401);
    assert_eq!(with_wrong_key_status, 401);
    assert_eq!(with_key_status, 200);
  }
}
