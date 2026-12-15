use axum::{
  Json, Router,
  extract::{Path, Query, State},
  routing::{get, post},
};

use crate::{
  app_state::AppState,
  appointments::{Appointment, AppointmentListQuery, AppointmentRejection},
  auth::CurrentStaff,
  error::ApiError,
};

/// `/api/appointments`: staff reviewing appointment requests.
pub struct AppointmentRoutes;

impl AppointmentRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/", get(Self::list))
      .route("/{appointment_id}/approve", post(Self::approve))
      .route("/{appointment_id}/reject", post(Self::reject))
  }

  /// `GET /?status=pending`
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - The same as
  ///   [`AppointmentScheduler::list`](crate::appointments::AppointmentScheduler::list).
  async fn list(
    State(state): State<AppState>,
    _current_staff: CurrentStaff,
    Query(query): Query<AppointmentListQuery>,
  ) -> Result<Json<Vec<Appointment>>, ApiError> {
    let appointments = state.scheduler().list(query.status).await?;

    Ok(Json(appointments))
  }

  /// `POST /{appointment_id}/approve`
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - The same as
  ///   [`AppointmentScheduler::approve`](crate::appointments::AppointmentScheduler::approve).
  async fn approve(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Path(appointment_id): Path<i64>,
  ) -> Result<Json<Appointment>, ApiError> {
    let appointment = state
      .scheduler()
      .approve(appointment_id, current_staff.account.id)
      .await?;

    Ok(Json(appointment))
  }

  /// `POST /{appointment_id}/reject` with an [`AppointmentRejection`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - The same as
  ///   [`AppointmentScheduler::reject`](crate::appointments::AppointmentScheduler::reject).
  async fn reject(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Path(appointment_id): Path<i64>,
    Json(rejection): Json<AppointmentRejection>,
  ) -> Result<Json<Appointment>, ApiError> {
    let appointment = state
      .scheduler()
      .reject(appointment_id, current_staff.account.id, &rejection)
      .await?;

    Ok(Json(appointment))
  }
}
