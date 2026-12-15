use axum::{
  Json, Router,
  extract::{Path, Query, State},
  http::StatusCode,
  routing::{get, put},
};

use crate::{
  app_state::AppState,
  appointments::{
    AppointmentRequest, AppointmentRequestResult, DesktopAppointmentFeed,
    DesktopAppointmentFeedQuery,
  },
  auth::DesktopClient,
  error::ApiError,
  services::{DesktopService, Service},
};

/// `/api/desktop`: what the desktop app calls, with its API key, to send its
/// services, request appointments, follow up on them and copy decided ones.
pub struct DesktopRoutes;

impl DesktopRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/ping", get(Self::ping))
      .route("/services", get(Self::services))
      .route("/services/{desktop_service_id}", put(Self::save_service))
      .route(
        "/appointments",
        get(Self::appointments).post(Self::request_appointment),
      )
      .route("/appointments/{appointment_number}", get(Self::appointment))
  }

  /// `GET /ping`: lets the desktop app test its address and key.
  ///
  /// # Errors
  ///
  /// [`ApiError::InvalidApiKey`] when the API key is missing or wrong.
  async fn ping(_desktop_client: DesktopClient) -> StatusCode {
    StatusCode::NO_CONTENT
  }

  /// `PUT /services/{desktop_service_id}` with a [`DesktopService`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::InvalidApiKey`] when the API key is missing or wrong.
  /// - The same as
  ///   [`ServiceCatalogue::save_from_desktop`](crate::services::ServiceCatalogue::save_from_desktop).
  async fn save_service(
    State(state): State<AppState>,
    _desktop_client: DesktopClient,
    Path(desktop_service_id): Path<i64>,
    Json(desktop_service): Json<DesktopService>,
  ) -> Result<StatusCode, ApiError> {
    state
      .services()
      .save_from_desktop(desktop_service_id, &desktop_service)
      .await?;

    Ok(StatusCode::NO_CONTENT)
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

  /// `GET /appointments?since=<RFC 3339>`: appointments approved, rejected or
  /// cancelled since the last sync.
  ///
  /// # Errors
  ///
  /// - [`ApiError::InvalidApiKey`] when the API key is missing or wrong.
  /// - The same as
  ///   [`AppointmentScheduler::changed_since`](crate::appointments::AppointmentScheduler::changed_since).
  async fn appointments(
    State(state): State<AppState>,
    _desktop_client: DesktopClient,
    Query(query): Query<DesktopAppointmentFeedQuery>,
  ) -> Result<Json<DesktopAppointmentFeed>, ApiError> {
    let feed = state.scheduler().changed_since(query.since).await?;

    Ok(Json(feed))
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
  use http_body_util::BodyExt;
  use serde_json::{Value, json};
  use sqlx::PgPool;
  use tower::ServiceExt;

  use crate::{
    appointments::AppointmentScheduler,
    auth::API_KEY_HEADER,
    routes::ApiRouter,
    services::{Service, ServiceCatalogue, ServiceUpdate},
    staff::StaffRole,
    test_support::TestData,
  };

  /// Sends a published "Oil change" to `PUT /api/desktop/services/7`, with
  /// `api_key`, returning the response's status.
  async fn put_service(pool: PgPool, api_key: &str, price: f64, is_published: bool) -> u16 {
    let body = format!(
      r#"{{"name":"Oil change","description":"Drains the oil","categoryName":"Engine",
          "durationMinutes":45,"price":{price},"desktopVersionId":12,"versionNumber":3,
          "published":{is_published}}}"#
    );
    let request = Request::put("/api/desktop/services/7")
      .header("content-type", "application/json")
      .header(API_KEY_HEADER, api_key)
      .body(Body::from(body))
      .unwrap();

    let response = ApiRouter::build(TestData::app_state(pool))
      .oneshot(request)
      .await
      .unwrap();
    response.status().as_u16()
  }

  /// Every service, hidden ones included.
  async fn all_services(pool: PgPool) -> Vec<Service> {
    ServiceCatalogue::new(pool).list(true).await.unwrap()
  }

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

  #[sqlx::test]
  async fn adds_a_new_published_service(pool: PgPool) {
    let status = put_service(pool.clone(), TestData::DESKTOP_API_KEY, 89.99, true).await;

    let services = all_services(pool).await;
    assert_eq!(status, 204);
    assert_eq!(services.len(), 1);
    assert_eq!(services[0].name, "Oil change");
    assert_eq!(services[0].description.as_deref(), Some("Drains the oil"));
    assert_eq!(services[0].category_name.as_deref(), Some("Engine"));
    assert_eq!(services[0].duration_minutes, 45);
    assert_eq!(services[0].price, Some(89.99));
    assert_eq!(services[0].version_number, Some(3));
    assert!(services[0].is_active);
  }

  #[sqlx::test]
  async fn updates_a_known_service_and_keeps_the_staff_switch(pool: PgPool) {
    put_service(pool.clone(), TestData::DESKTOP_API_KEY, 89.99, true).await;
    let service_id = all_services(pool.clone()).await[0].id;
    let staff_switch_off = ServiceUpdate {
      is_active: Some(false),
      ..Default::default()
    };
    ServiceCatalogue::new(pool.clone())
      .update(service_id, &staff_switch_off)
      .await
      .unwrap();

    let status = put_service(pool.clone(), TestData::DESKTOP_API_KEY, 95.5, true).await;

    let services = all_services(pool).await;
    assert_eq!(status, 204);
    assert_eq!(services.len(), 1);
    assert_eq!(services[0].id, service_id);
    assert_eq!(services[0].price, Some(95.5));
    assert!(!services[0].is_active);
  }

  #[sqlx::test]
  async fn hides_an_unpublished_service_from_booking(pool: PgPool) {
    put_service(pool.clone(), TestData::DESKTOP_API_KEY, 89.99, true).await;

    let status = put_service(pool.clone(), TestData::DESKTOP_API_KEY, 89.99, false).await;

    let bookable_services = ServiceCatalogue::new(pool.clone())
      .list(false)
      .await
      .unwrap();
    assert_eq!(status, 204);
    assert!(bookable_services.is_empty());
    assert_eq!(all_services(pool).await.len(), 1);
  }

  #[sqlx::test]
  async fn refuses_a_service_without_the_right_key(pool: PgPool) {
    let status = put_service(pool.clone(), "wrong key", 89.99, true).await;

    assert_eq!(status, 401);
    assert!(all_services(pool).await.is_empty());
  }

  #[sqlx::test]
  async fn refuses_a_negative_price(pool: PgPool) {
    let status = put_service(pool.clone(), TestData::DESKTOP_API_KEY, -1.0, true).await;

    assert_eq!(status, 400);
    assert!(all_services(pool).await.is_empty());
  }

  #[sqlx::test]
  async fn answers_a_ping_only_with_the_key(pool: PgPool) {
    let router = ApiRouter::build(TestData::app_state(pool));
    let with_key = Request::get("/api/desktop/ping")
      .header(API_KEY_HEADER, TestData::DESKTOP_API_KEY)
      .body(Body::empty())
      .unwrap();
    let without_key = Request::get("/api/desktop/ping")
      .body(Body::empty())
      .unwrap();

    let with_key_status = router.clone().oneshot(with_key).await.unwrap().status();
    let without_key_status = router.oneshot(without_key).await.unwrap().status();

    assert_eq!(with_key_status, 204);
    assert_eq!(without_key_status, 401);
  }

  /// Sends `GET /api/desktop/appointments` with `query` and `api_key`,
  /// returning the response's status and JSON body.
  async fn get_appointments(pool: PgPool, query: &str, api_key: &str) -> (u16, Value) {
    let request = Request::get(format!("/api/desktop/appointments{query}"))
      .header(API_KEY_HEADER, api_key)
      .body(Body::empty())
      .unwrap();

    let response = ApiRouter::build(TestData::app_state(pool))
      .oneshot(request)
      .await
      .unwrap();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&body).unwrap_or(Value::Null);

    (status, json)
  }

  #[sqlx::test]
  async fn sends_approved_appointments_to_the_desktop(pool: PgPool) {
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    let scheduler = AppointmentScheduler::new(pool.clone());
    let result = scheduler
      .request(&TestData::request(service_id, 24))
      .await
      .unwrap();
    let appointment_id: i64 =
      sqlx::query_scalar("SELECT id FROM appointment WHERE appointment_number = $1")
        .bind(&result.appointment_number)
        .fetch_one(&pool)
        .await
        .unwrap();
    scheduler.approve(appointment_id, staff.id).await.unwrap();

    let (status, body) = get_appointments(pool, "", TestData::DESKTOP_API_KEY).await;

    let appointment = &body["appointments"][0];
    assert_eq!(status, 200);
    assert_eq!(body["appointments"].as_array().unwrap().len(), 1);
    assert_eq!(appointment["id"], appointment_id);
    assert_eq!(appointment["appointmentNumber"], result.appointment_number);
    assert_eq!(appointment["status"], "approved");
    assert_eq!(appointment["desktopVersionId"], Value::Null);
    assert_eq!(
      appointment["customer"],
      json!({ "name": "Ada", "email": "ada@example.com", "phoneNumber": null })
    );
    assert!(
      appointment["dateOccurring"]
        .as_str()
        .unwrap()
        .ends_with('Z')
    );
    assert!(appointment["updatedAt"].is_string());
    assert!(body["now"].is_string());
  }

  #[sqlx::test]
  async fn reads_appointments_since_a_cursor(pool: PgPool) {
    let (status, body) = get_appointments(
      pool,
      "?since=2026-12-14T15:00:00Z",
      TestData::DESKTOP_API_KEY,
    )
    .await;

    assert_eq!(status, 200);
    assert_eq!(body["appointments"], json!([]));
  }

  #[sqlx::test]
  async fn refuses_the_appointments_without_the_right_key(pool: PgPool) {
    let (status, _) = get_appointments(pool, "", "wrong key").await;

    assert_eq!(status, 401);
  }
}
