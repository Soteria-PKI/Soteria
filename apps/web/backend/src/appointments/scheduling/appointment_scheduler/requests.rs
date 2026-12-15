use chrono::Utc;

use super::AppointmentScheduler;
use crate::{
  appointments::{AppointmentRequest, AppointmentRequestResult, ScheduleConflict, TimeSlot},
  error::ApiError,
};

impl AppointmentScheduler {
  /// Records a request from the web portal's booking page
  /// as a pending appointment, and creates or updates its customer (found by
  /// email).
  ///
  /// # Errors
  ///
  /// - [`ApiError::Validation`] when the customer's details are invalid.
  /// - [`ScheduleConflict::InThePast`] when the date isn't in the future.
  /// - [`ScheduleConflict::ServiceUnavailable`] when the service doesn't
  ///   exist or is inactive.
  /// - [`ScheduleConflict::SlotTaken`] when an approved appointment for the
  ///   same service already shares some of its time.
  pub async fn request(
    &self,
    request: &AppointmentRequest,
  ) -> Result<AppointmentRequestResult, ApiError> {
    let customer = request.customer.validated()?;
    if request.date_occurring <= Utc::now() {
      return Err(ScheduleConflict::InThePast.into());
    }

    let mut transaction = self.pool.begin().await?;
    // desktop_version_id copied so desktop app gets version that was booked.
    let active_service: Option<(i32, Option<i64>)> = sqlx::query_as(
      "SELECT duration_minutes, desktop_version_id FROM service WHERE id = $1 AND is_active",
    )
    .bind(request.service_id)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((duration_minutes, desktop_version_id)) = active_service else {
      return Err(
        ScheduleConflict::ServiceUnavailable {
          service_id: request.service_id,
        }
        .into(),
      );
    };

    let time_slot = TimeSlot::starting_at(request.date_occurring, duration_minutes);
    let overlapping_appointment_number =
      Self::find_overlapping_approved(&mut transaction, None, request.service_id, time_slot)
        .await?;
    if overlapping_appointment_number.is_some() {
      return Err(ScheduleConflict::SlotTaken.into());
    }

    let customer_id: i64 = sqlx::query_scalar(
      "INSERT INTO customer (name, email, phone_number) VALUES ($1, $2, $3) \
       ON CONFLICT (email) DO UPDATE SET name = EXCLUDED.name, phone_number = EXCLUDED.phone_number \
       RETURNING id",
    )
    .bind(&customer.name)
    .bind(&customer.email)
    .bind(&customer.phone_number)
    .fetch_one(&mut *transaction)
    .await?;
    let result = sqlx::query_as(
      "INSERT INTO appointment (date_occurring, service_id, customer_id, desktop_version_id) \
       VALUES ($1, $2, $3, $4) \
       RETURNING appointment_number, date_occurring, status, rejection_reason",
    )
    .bind(request.date_occurring)
    .bind(request.service_id)
    .bind(customer_id)
    .bind(desktop_version_id)
    .fetch_one(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(result)
  }
}

#[cfg(test)]
mod tests {
  use sqlx::PgPool;

  use super::*;
  use crate::{
    appointments::{AppointmentLookup, AppointmentStatus},
    staff::StaffRole,
    test_support::TestData,
  };

  #[sqlx::test]
  async fn records_a_pending_appointment(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool);
    let service_id = test_data.service(60, true).await;
    let request = TestData::request(service_id, 24);

    let result = scheduler.request(&request).await.unwrap();

    let lookup = AppointmentLookup {
      appointment_number: result.appointment_number.clone(),
      email: request.customer.email.clone(),
    };
    assert_eq!(result.status, AppointmentStatus::Pending);
    assert!(result.appointment_number.starts_with("RDV-"));
    assert_eq!(scheduler.find_for_customer(&lookup).await.unwrap(), result);
  }

  #[sqlx::test]
  async fn reuses_the_customer_with_the_same_email(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let service_id = TestData::new(pool.clone()).service(60, true).await;
    let first_request = TestData::request(service_id, 24);
    let mut second_request = TestData::request(service_id, 48);
    second_request.customer.name = "Ada L.".to_string();

    scheduler.request(&first_request).await.unwrap();
    scheduler.request(&second_request).await.unwrap();
    let customer_names: Vec<String> = sqlx::query_scalar("SELECT name FROM customer")
      .fetch_all(&pool)
      .await
      .unwrap();

    assert_eq!(customer_names, vec!["Ada L.".to_string()]);
  }

  #[sqlx::test]
  async fn refuses_a_time_taken_by_an_approved_appointment(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(120, true).await;
    let first = scheduler
      .request(&TestData::request(service_id, 24))
      .await
      .unwrap();
    let first_id: i64 =
      sqlx::query_scalar("SELECT id FROM appointment WHERE appointment_number = $1")
        .bind(&first.appointment_number)
        .fetch_one(&pool)
        .await
        .unwrap();

    let while_pending_result = scheduler.request(&TestData::request(service_id, 25)).await;
    scheduler.approve(first_id, staff.id).await.unwrap();
    let once_approved_result = scheduler.request(&TestData::request(service_id, 25)).await;
    let after_result = scheduler.request(&TestData::request(service_id, 26)).await;

    assert!(while_pending_result.is_ok());
    assert!(matches!(
      once_approved_result,
      Err(ApiError::ScheduleConflict(ScheduleConflict::SlotTaken))
    ));
    assert!(after_result.is_ok());
  }

  #[sqlx::test]
  async fn refuses_past_dates_and_inactive_services(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool);
    let active_service_id = test_data.service(60, true).await;
    let inactive_service_id = test_data.service(60, false).await;

    let past_result = scheduler
      .request(&TestData::request(active_service_id, -1))
      .await;
    let inactive_result = scheduler
      .request(&TestData::request(inactive_service_id, 24))
      .await;

    assert!(matches!(
      past_result,
      Err(ApiError::ScheduleConflict(ScheduleConflict::InThePast))
    ));
    assert!(matches!(
      inactive_result,
      Err(ApiError::ScheduleConflict(
        ScheduleConflict::ServiceUnavailable { .. }
      ))
    ));
  }
}
