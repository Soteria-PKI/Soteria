use chrono::{TimeDelta, Utc};
use sqlx::PgPool;

use crate::{
  app_state::AppState,
  appointments::AppointmentRequest,
  auth::{SESSION_COOKIE_NAME, SessionStore},
  customers::CustomerDetails,
  staff::{NewStaffAccount, StaffAccount, StaffDirectory, StaffRole},
};

/// Creates the rows tests need, in the test's own database.
pub struct TestData {
  pool: PgPool,
}

impl TestData {
  /// The password of every account made by [`TestData::staff`].
  pub const PASSWORD: &str = "correct horse battery";
  /// The name of every service made by [`TestData::service`].
  pub const SERVICE_NAME: &str = "Brake inspection";
  /// The key in [`TestData::app_state`].
  pub const DESKTOP_API_KEY: &str = "test desktop key";

  pub fn new(pool: PgPool) -> Self {
    Self { pool }
  }

  pub fn app_state(pool: PgPool) -> AppState {
    AppState {
      pool,
      desktop_api_key: Self::DESKTOP_API_KEY.to_string(),
      is_cookie_secure: false,
    }
  }

  /// A request from the same customer, `hours_from_now` (negative for the
  /// past).
  pub fn request(service_id: i64, hours_from_now: i64) -> AppointmentRequest {
    AppointmentRequest {
      service_id,
      date_occurring: Utc::now() + TimeDelta::hours(hours_from_now),
      customer: CustomerDetails {
        name: "Ada".to_string(),
        email: "ada@example.com".to_string(),
        phone_number: None,
      },
    }
  }

  /// Creates a service, returning its id.
  pub async fn service(&self, duration_minutes: i32, is_active: bool) -> i64 {
    sqlx::query_scalar(
      "INSERT INTO service (name, description, duration_minutes, is_active) \
       VALUES ($1, 'Checks the brakes', $2, $3) RETURNING id",
    )
    .bind(Self::SERVICE_NAME)
    .bind(duration_minutes)
    .bind(is_active)
    .fetch_one(&self.pool)
    .await
    .unwrap()
  }

  /// Creates an account with a unique username and [`TestData::PASSWORD`].
  pub async fn staff(&self, role: StaffRole) -> StaffAccount {
    let account_count: i64 = sqlx::query_scalar("SELECT count(*) FROM staff_account")
      .fetch_one(&self.pool)
      .await
      .unwrap();
    let new_account = NewStaffAccount {
      username: format!("staff{account_count}"),
      password: Self::PASSWORD.to_string(),
      role,
    };

    StaffDirectory::new(self.pool.clone())
      .create(&new_account)
      .await
      .unwrap()
  }

  /// Creates an account and logs it in, returning the `Cookie` header to send.
  pub async fn session_cookie(&self, role: StaffRole) -> String {
    let account = self.staff(role).await;
    let token = SessionStore::new(self.pool.clone())
      .create(account.id)
      .await
      .unwrap();

    format!("{SESSION_COOKIE_NAME}={token}")
  }
}
