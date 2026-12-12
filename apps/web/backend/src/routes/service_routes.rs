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
  services::{NewService, Service, ServiceUpdate},
};

/// `/api/services`: the service catalogue, seen by staff and managed by
/// administrators.
pub struct ServiceRoutes;

impl ServiceRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/", get(Self::list).post(Self::create))
      .route("/{service_id}", patch(Self::update))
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

  /// `POST /` with a [`NewService`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - [`ApiError::Forbidden`] when the staff member isn't an administrator.
  /// - The same as
  ///   [`ServiceCatalogue::create`](crate::services::ServiceCatalogue::create).
  async fn create(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Json(new_service): Json<NewService>,
  ) -> Result<(StatusCode, Json<Service>), ApiError> {
    current_staff.require_administrator()?;

    let service = state.services().create(&new_service).await?;
    Ok((StatusCode::CREATED, Json(service)))
  }

  /// `PATCH /{service_id}` with a [`ServiceUpdate`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - [`ApiError::Forbidden`] when the staff member isn't an administrator.
  /// - The same as
  ///   [`ServiceCatalogue::update`](crate::services::ServiceCatalogue::update).
  async fn update(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Path(service_id): Path<i64>,
    Json(update): Json<ServiceUpdate>,
  ) -> Result<Json<Service>, ApiError> {
    current_staff.require_administrator()?;

    let service = state.services().update(service_id, &update).await?;
    Ok(Json(service))
  }
}
