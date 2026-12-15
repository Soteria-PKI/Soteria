use axum::{
  Json, Router,
  extract::{Path, Query, State},
  http::StatusCode,
  routing::{get, post},
};

use crate::{
  app_state::AppState,
  appointments::{
    AppointmentLookup, AppointmentRequest, AppointmentRequestResult, BusySlot, BusySlotQuery,
  },
  error::ApiError,
  services::Service,
};

/// `/api/public`: what customers call, without logging in, from the web
/// portal's booking and tracking pages.
pub struct PublicRoutes;

impl PublicRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/services", get(Self::services))
      .route("/services/{service_id}/busy", get(Self::busy_slots))
      .route("/appointments", post(Self::request_appointment))
      .route("/appointments/lookup", post(Self::lookup))
      .route("/appointments/cancel", post(Self::cancel))
  }

  /// `GET /services`: the services that can be booked.
  ///
  /// # Errors
  ///
  /// The same as
  /// [`ServiceCatalogue::list`](crate::services::ServiceCatalogue::list).
  async fn services(State(state): State<AppState>) -> Result<Json<Vec<Service>>, ApiError> {
    let services = state.services().list(false).await?;

    Ok(Json(services))
  }

  /// `GET /services/{service_id}/busy?from=…&to=…`: the times already taken,
  /// see [`BusySlotQuery`].
  ///
  /// # Errors
  ///
  /// The same as
  /// [`AppointmentScheduler::busy_slots`](crate::appointments::AppointmentScheduler::busy_slots).
  async fn busy_slots(
    State(state): State<AppState>,
    Path(service_id): Path<i64>,
    Query(query): Query<BusySlotQuery>,
  ) -> Result<Json<Vec<BusySlot>>, ApiError> {
    let busy_slots = state
      .scheduler()
      .busy_slots(service_id, query.from, query.to)
      .await?;

    Ok(Json(busy_slots))
  }

  /// `POST /appointments` with an [`AppointmentRequest`].
  ///
  /// # Errors
  ///
  /// The same as
  /// [`AppointmentScheduler::request`](crate::appointments::AppointmentScheduler::request).
  async fn request_appointment(
    State(state): State<AppState>,
    Json(request): Json<AppointmentRequest>,
  ) -> Result<(StatusCode, Json<AppointmentRequestResult>), ApiError> {
    let result = state.scheduler().request(&request).await?;

    Ok((StatusCode::CREATED, Json(result)))
  }

  /// `POST /appointments/lookup` with an [`AppointmentLookup`]. A `POST`, so
  /// the email isn't in the URL, where it would be logged.
  ///
  /// # Errors
  ///
  /// The same as
  /// [`AppointmentScheduler::find_for_customer`](crate::appointments::AppointmentScheduler::find_for_customer).
  async fn lookup(
    State(state): State<AppState>,
    Json(lookup): Json<AppointmentLookup>,
  ) -> Result<Json<AppointmentRequestResult>, ApiError> {
    let result = state.scheduler().find_for_customer(&lookup).await?;

    Ok(Json(result))
  }

  /// `POST /appointments/cancel` with an [`AppointmentLookup`].
  ///
  /// # Errors
  ///
  /// The same as
  /// [`AppointmentScheduler::cancel`](crate::appointments::AppointmentScheduler::cancel).
  async fn cancel(
    State(state): State<AppState>,
    Json(lookup): Json<AppointmentLookup>,
  ) -> Result<Json<AppointmentRequestResult>, ApiError> {
    let result = state.scheduler().cancel(&lookup).await?;

    Ok(Json(result))
  }
}

#[cfg(test)]
mod tests {
  use axum::{body::Body, http::Request};
  use sqlx::PgPool;
  use tower::ServiceExt;

  use crate::{routes::ApiRouter, test_support::TestData};

  /// Sends `body` as JSON to `path`, returning the response's status.
  async fn post_status(pool: PgPool, path: &str, body: String) -> u16 {
    let request = Request::post(path)
      .header("content-type", "application/json")
      .body(Body::from(body))
      .unwrap();

    let response = ApiRouter::build(TestData::app_state(pool))
      .oneshot(request)
      .await
      .unwrap();
    response.status().as_u16()
  }

  #[sqlx::test]
  async fn lets_customers_book_and_look_up_without_a_key(pool: PgPool) {
    let service_id = TestData::new(pool.clone()).service(60, true).await;
    let request = TestData::request(service_id, 24);
    let services_request = Request::get("/api/public/services")
      .body(Body::empty())
      .unwrap();

    let services_status = ApiRouter::build(TestData::app_state(pool.clone()))
      .oneshot(services_request)
      .await
      .unwrap()
      .status();
    let booking_status = post_status(
      pool.clone(),
      "/api/public/appointments",
      serde_json::to_string(&request).unwrap(),
    )
    .await;
    let right_email_status = post_status(
      pool.clone(),
      "/api/public/appointments/lookup",
      r#"{"appointmentNumber":"RDV-000001","email":"ada@example.com"}"#.to_string(),
    )
    .await;
    let wrong_email_status = post_status(
      pool,
      "/api/public/appointments/lookup",
      r#"{"appointmentNumber":"RDV-000001","email":"eve@example.com"}"#.to_string(),
    )
    .await;

    assert_eq!(services_status, 200);
    assert_eq!(booking_status, 201);
    assert_eq!(right_email_status, 200);
    assert_eq!(wrong_email_status, 404);
  }
}
