use axum::{
  Json, Router,
  extract::{Path, State},
  http::StatusCode,
  routing::{get, patch},
};

use crate::{
  app_state::AppState,
  auth::CurrentStaff,
  error::ApiError,
  services::{Service, ServiceAvailability},
};

/// `/api/services`: the service catalogue sent by the desktop app, seen by
/// staff and shown or hidden on the booking page by administrators.
pub struct ServiceRoutes;

impl ServiceRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/", get(Self::list))
      .route("/{service_id}/availability", patch(Self::set_availability))
  }

  /// `GET /`: every service, inactive ones included.
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - The same as
  ///   [`ServiceCatalogue::list`](crate::services::ServiceCatalogue::list).
  async fn list(
    State(state): State<AppState>,
    _current_staff: CurrentStaff,
  ) -> Result<Json<Vec<Service>>, ApiError> {
    let services = state.services().list(true).await?;

    Ok(Json(services))
  }

  /// `PATCH /{service_id}/availability` with a [`ServiceAvailability`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - [`ApiError::Forbidden`] when the staff member isn't an administrator.
  /// - The same as
  ///   [`ServiceCatalogue::set_availability`](crate::services::ServiceCatalogue::set_availability).
  async fn set_availability(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Path(service_id): Path<i64>,
    Json(availability): Json<ServiceAvailability>,
  ) -> Result<StatusCode, ApiError> {
    current_staff.require_administrator()?;

    state
      .services()
      .set_availability(service_id, availability.is_active)
      .await?;
    Ok(StatusCode::NO_CONTENT)
  }
}

#[cfg(test)]
mod tests {
  use axum::{body::Body, http::Request};
  use sqlx::PgPool;
  use tower::ServiceExt;

  use crate::{
    routes::ApiRouter, services::ServiceCatalogue, staff::StaffRole, test_support::TestData,
  };

  /// Sends `PATCH /api/services/{service_id}/availability` with `isActive`, as
  /// a logged-in staff member with `role`, returning the response's status.
  async fn set_availability_as(
    pool: PgPool,
    role: StaffRole,
    service_id: i64,
    is_active: bool,
  ) -> u16 {
    let cookie = TestData::new(pool.clone()).session_cookie(role).await;
    let request = Request::patch(format!("/api/services/{service_id}/availability"))
      .header("cookie", cookie)
      .header("content-type", "application/json")
      .body(Body::from(format!(r#"{{"isActive":{is_active}}}"#)))
      .unwrap();

    let response = ApiRouter::build(TestData::app_state(pool))
      .oneshot(request)
      .await
      .unwrap();
    response.status().as_u16()
  }

  #[sqlx::test]
  async fn hides_and_shows_a_service_on_the_booking_page(pool: PgPool) {
    let catalogue = ServiceCatalogue::new(pool.clone());
    let service_id = TestData::new(pool.clone()).service(60, true).await;

    let hide_status =
      set_availability_as(pool.clone(), StaffRole::Administrator, service_id, false).await;
    let services_after_hide = catalogue.list(false).await.unwrap();
    let show_status =
      set_availability_as(pool.clone(), StaffRole::Administrator, service_id, true).await;
    let services_after_show = catalogue.list(false).await.unwrap();

    assert_eq!(hide_status, 204);
    assert!(services_after_hide.is_empty());
    assert_eq!(show_status, 204);
    assert_eq!(services_after_show.len(), 1);
    assert_eq!(services_after_show[0].id, service_id);
  }

  #[sqlx::test]
  async fn only_administrators_change_availability(pool: PgPool) {
    let service_id = TestData::new(pool.clone()).service(60, true).await;
    let unauthenticated_request =
      Request::patch(format!("/api/services/{service_id}/availability"))
        .header("content-type", "application/json")
        .body(Body::from(r#"{"isActive":false}"#))
        .unwrap();

    let unauthenticated_status = ApiRouter::build(TestData::app_state(pool.clone()))
      .oneshot(unauthenticated_request)
      .await
      .unwrap()
      .status();
    let internal_status =
      set_availability_as(pool.clone(), StaffRole::Internal, service_id, false).await;

    let services = ServiceCatalogue::new(pool).list(false).await.unwrap();
    assert_eq!(unauthenticated_status, 401);
    assert_eq!(internal_status, 403);
    assert_eq!(services.len(), 1);
  }

  #[sqlx::test]
  async fn answers_not_found_for_an_unknown_service(pool: PgPool) {
    let status = set_availability_as(pool, StaffRole::Administrator, 999, false).await;

    assert_eq!(status, 404);
  }
}
