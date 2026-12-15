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
  staff::{NewStaffAccount, StaffAccount, StaffAccountUpdate},
};

/// `/api/staff`: administrators managing staff accounts.
pub struct StaffRoutes;

impl StaffRoutes {
  pub fn router() -> Router<AppState> {
    Router::new()
      .route("/", get(Self::list).post(Self::create))
      .route("/{account_id}", patch(Self::update))
  }

  /// `GET /`
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - [`ApiError::Forbidden`] when the staff member isn't an administrator.
  /// - The same as
  ///   [`StaffDirectory::list`](crate::staff::StaffDirectory::list).
  async fn list(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
  ) -> Result<Json<Vec<StaffAccount>>, ApiError> {
    current_staff.require_administrator()?;

    let accounts = state.staff().list().await?;
    Ok(Json(accounts))
  }

  /// `POST /` with a [`NewStaffAccount`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - [`ApiError::Forbidden`] when the staff member isn't an administrator.
  /// - The same as
  ///   [`StaffDirectory::create`](crate::staff::StaffDirectory::create).
  async fn create(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Json(new_account): Json<NewStaffAccount>,
  ) -> Result<(StatusCode, Json<StaffAccount>), ApiError> {
    current_staff.require_administrator()?;

    let account = state.staff().create(&new_account).await?;
    Ok((StatusCode::CREATED, Json(account)))
  }

  /// `PATCH /{account_id}` with a [`StaffAccountUpdate`].
  ///
  /// # Errors
  ///
  /// - [`ApiError::Unauthenticated`] when no staff member is logged in.
  /// - [`ApiError::Forbidden`] when the staff member isn't an administrator.
  /// - The same as
  ///   [`StaffDirectory::update`](crate::staff::StaffDirectory::update).
  async fn update(
    State(state): State<AppState>,
    current_staff: CurrentStaff,
    Path(account_id): Path<i64>,
    Json(update): Json<StaffAccountUpdate>,
  ) -> Result<Json<StaffAccount>, ApiError> {
    current_staff.require_administrator()?;

    let account = state
      .staff()
      .update(account_id, &update, &current_staff.account)
      .await?;
    Ok(Json(account))
  }
}

#[cfg(test)]
mod tests {
  use axum::{body::Body, http::Request};
  use sqlx::PgPool;
  use tower::ServiceExt;

  use crate::{routes::ApiRouter, staff::StaffRole, test_support::TestData};

  /// Lists the staff as a logged-in staff member with `role`, returning the
  /// response's status.
  async fn list_status_as(pool: PgPool, role: StaffRole) -> u16 {
    let test_data = TestData::new(pool.clone());
    let cookie = test_data.session_cookie(role).await;
    let request = Request::get("/api/staff")
      .header("cookie", cookie)
      .body(Body::empty())
      .unwrap();

    let response = ApiRouter::build(TestData::app_state(pool))
      .oneshot(request)
      .await
      .unwrap();
    response.status().as_u16()
  }

  #[sqlx::test]
  async fn only_administrators_manage_staff(pool: PgPool) {
    let unauthenticated_request = Request::get("/api/staff").body(Body::empty()).unwrap();

    let unauthenticated_status = ApiRouter::build(TestData::app_state(pool.clone()))
      .oneshot(unauthenticated_request)
      .await
      .unwrap()
      .status();

    assert_eq!(unauthenticated_status, 401);
    assert_eq!(list_status_as(pool.clone(), StaffRole::Internal).await, 403);
    assert_eq!(list_status_as(pool, StaffRole::Administrator).await, 200);
  }
}
