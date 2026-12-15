use chrono::{DateTime, Utc};

use super::AppointmentScheduler;
use crate::{
  appointments::{
    AppointmentLookup, AppointmentRequestResult, AppointmentStatus, ScheduleConflict,
  },
  error::ApiError,
};

impl AppointmentScheduler {
  /// Cancels a pending or approved appointment for the customer who requested
  /// it, from the web portal's tracking page. Its time is then free for
  /// others.
  ///
  /// # Errors
  ///
  /// - [`ApiError::NotFound`] when no appointment has this number and email.
  /// - [`ScheduleConflict::NotCancellable`] when it was rejected or already
  ///   cancelled.
  /// - [`ScheduleConflict::InThePast`] when it has already started.
  pub async fn cancel(
    &self,
    lookup: &AppointmentLookup,
  ) -> Result<AppointmentRequestResult, ApiError> {
    let lookup = lookup.normalized();

    let mut transaction = self.pool.begin().await?;
    // Locked so a staff member can't approve or reject it at the same time.
    let row: Option<(i64, AppointmentStatus, DateTime<Utc>)> = sqlx::query_as(
      "SELECT a.id, a.status, a.date_occurring \
       FROM appointment a JOIN customer c ON c.id = a.customer_id \
       WHERE a.appointment_number = $1 AND c.email = $2 FOR UPDATE OF a",
    )
    .bind(&lookup.appointment_number)
    .bind(&lookup.email)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((appointment_id, status, date_occurring)) = row else {
      return Err(ApiError::NotFound("appointment"));
    };

    let is_cancellable = matches!(
      status,
      AppointmentStatus::Pending | AppointmentStatus::Approved
    );
    if !is_cancellable {
      return Err(ScheduleConflict::NotCancellable { status }.into());
    }

    if date_occurring <= Utc::now() {
      return Err(ScheduleConflict::InThePast.into());
    }

    let result = sqlx::query_as(
      "UPDATE appointment SET status = 'cancelled', cancelled_at = now(), updated_at = now() \
       WHERE id = $1 RETURNING appointment_number, date_occurring, status, rejection_reason",
    )
    .bind(appointment_id)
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
  use crate::{appointments::AppointmentRejection, staff::StaffRole, test_support::TestData};

  /// The lookup Ada, the customer of [`TestData::request`], gives for
  /// `appointment_number`.
  fn lookup_for(appointment_number: &str) -> AppointmentLookup {
    AppointmentLookup {
      appointment_number: appointment_number.to_string(),
      email: "ada@example.com".to_string(),
    }
  }

  /// Requests an appointment `hours_from_now`, returning its number and id.
  async fn requested(pool: &PgPool, service_id: i64, hours_from_now: i64) -> (String, i64) {
    let result = AppointmentScheduler::new(pool.clone())
      .request(&TestData::request(service_id, hours_from_now))
      .await
      .unwrap();
    let appointment_id =
      sqlx::query_scalar("SELECT id FROM appointment WHERE appointment_number = $1")
        .bind(&result.appointment_number)
        .fetch_one(pool)
        .await
        .unwrap();

    (result.appointment_number, appointment_id)
  }

  #[sqlx::test]
  async fn cancels_pending_and_approved_appointments(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    let (pending_number, _) = requested(&pool, service_id, 24).await;
    let (approved_number, approved_id) = requested(&pool, service_id, 48).await;

    scheduler.approve(approved_id, staff.id).await.unwrap();

    let pending_result = scheduler
      .cancel(&lookup_for(&pending_number))
      .await
      .unwrap();
    let approved_result = scheduler
      .cancel(&lookup_for(&approved_number))
      .await
      .unwrap();
    let cancelled_again_result = scheduler.cancel(&lookup_for(&pending_number)).await;

    assert_eq!(pending_result.status, AppointmentStatus::Cancelled);
    assert_eq!(approved_result.status, AppointmentStatus::Cancelled);
    assert!(matches!(
      cancelled_again_result,
      Err(ApiError::ScheduleConflict(
        ScheduleConflict::NotCancellable {
          status: AppointmentStatus::Cancelled
        }
      ))
    ));
  }

  #[sqlx::test]
  async fn refuses_rejected_past_or_unknown_appointments(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    let (rejected_number, rejected_id) = requested(&pool, service_id, 24).await;
    let (past_number, past_id) = requested(&pool, service_id, 48).await;

    scheduler
      .reject(rejected_id, staff.id, &AppointmentRejection::default())
      .await
      .unwrap();

    sqlx::query("UPDATE appointment SET date_occurring = now() - interval '1 hour' WHERE id = $1")
      .bind(past_id)
      .execute(&pool)
      .await
      .unwrap();

    let wrong_email_lookup = AppointmentLookup {
      appointment_number: past_number.clone(),
      email: "eve@example.com".to_string(),
    };

    let rejected_result = scheduler.cancel(&lookup_for(&rejected_number)).await;
    let past_result = scheduler.cancel(&lookup_for(&past_number)).await;
    let wrong_email_result = scheduler.cancel(&wrong_email_lookup).await;

    assert!(matches!(
      rejected_result,
      Err(ApiError::ScheduleConflict(
        ScheduleConflict::NotCancellable {
          status: AppointmentStatus::Rejected
        }
      ))
    ));
    assert!(matches!(
      past_result,
      Err(ApiError::ScheduleConflict(ScheduleConflict::InThePast))
    ));
    assert!(matches!(
      wrong_email_result,
      Err(ApiError::NotFound("appointment"))
    ));
  }
}
