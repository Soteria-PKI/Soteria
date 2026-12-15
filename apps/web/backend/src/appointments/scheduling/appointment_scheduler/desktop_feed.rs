use chrono::{DateTime, Utc};

use super::AppointmentScheduler;
use crate::{appointments::DesktopAppointmentFeed, error::ApiError};

impl AppointmentScheduler {
  /// Lists the approved, rejected and cancelled appointments whose status
  /// changed after `since` (all of them when `None`), for the desktop app's
  /// sync.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub async fn changed_since(
    &self,
    since: Option<DateTime<Utc>>,
  ) -> Result<DesktopAppointmentFeed, ApiError> {
    // now() is fixed for a whole transaction, so both queries see same time.
    let mut transaction = self.pool.begin().await?;
    let now: DateTime<Utc> = sqlx::query_scalar("SELECT now()")
      .fetch_one(&mut *transaction)
      .await?;
    let appointments = sqlx::query_as(
      "SELECT a.id, a.appointment_number, a.status, a.date_occurring, a.desktop_version_id, \
         c.name, c.email, c.phone_number, a.updated_at \
       FROM appointment a JOIN customer c ON c.id = a.customer_id \
       WHERE a.status IN ('approved', 'rejected', 'cancelled') \
         AND ($1 IS NULL OR a.updated_at > $1) \
       ORDER BY a.updated_at, a.id",
    )
    .bind(since)
    .fetch_all(&mut *transaction)
    .await?;

    transaction.commit().await?;
    Ok(DesktopAppointmentFeed { appointments, now })
  }
}

#[cfg(test)]
mod tests {
  use sqlx::PgPool;

  use super::*;
  use crate::{
    appointments::{
      AppointmentLookup, AppointmentRejection, AppointmentStatus, DesktopAppointment,
    },
    staff::StaffRole,
    test_support::TestData,
  };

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

  /// The ids of `appointments`, in their order.
  fn ids(appointments: &[DesktopAppointment]) -> Vec<i64> {
    appointments
      .iter()
      .map(|appointment| appointment.id)
      .collect()
  }

  #[sqlx::test]
  async fn lists_decided_appointments_but_not_pending_ones(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    requested(&pool, service_id, 24).await;
    let (approved_number, approved_id) = requested(&pool, service_id, 48).await;

    scheduler.approve(approved_id, staff.id).await.unwrap();
    let feed = scheduler.changed_since(None).await.unwrap();

    assert_eq!(ids(&feed.appointments), vec![approved_id]);
    let appointment = &feed.appointments[0];
    assert_eq!(appointment.appointment_number, approved_number);
    assert_eq!(appointment.status, AppointmentStatus::Approved);
    assert_eq!(appointment.customer.email, "ada@example.com");
    assert!(appointment.updated_at <= feed.now);
  }

  #[sqlx::test]
  async fn lists_only_changes_after_the_cursor(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    let (_, first_id) = requested(&pool, service_id, 24).await;
    let (_, second_id) = requested(&pool, service_id, 48).await;

    scheduler.approve(first_id, staff.id).await.unwrap();
    let first_feed = scheduler.changed_since(None).await.unwrap();
    scheduler.approve(second_id, staff.id).await.unwrap();
    let second_feed = scheduler.changed_since(Some(first_feed.now)).await.unwrap();
    let third_feed = scheduler
      .changed_since(Some(second_feed.now))
      .await
      .unwrap();

    assert_eq!(ids(&first_feed.appointments), vec![first_id]);
    assert_eq!(ids(&second_feed.appointments), vec![second_id]);
    assert!(third_feed.appointments.is_empty());
  }

  #[sqlx::test]
  async fn lists_an_appointment_again_after_a_cancel_or_a_reject(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    let (cancelled_number, cancelled_id) = requested(&pool, service_id, 24).await;
    let (_, rejected_id) = requested(&pool, service_id, 48).await;

    scheduler.approve(cancelled_id, staff.id).await.unwrap();
    let approved_feed = scheduler.changed_since(None).await.unwrap();
    let cancellation = AppointmentLookup {
      appointment_number: cancelled_number,
      email: "ada@example.com".to_string(),
    };
    scheduler.cancel(&cancellation).await.unwrap();
    scheduler
      .reject(rejected_id, staff.id, &AppointmentRejection::default())
      .await
      .unwrap();
    let changed_feed = scheduler
      .changed_since(Some(approved_feed.now))
      .await
      .unwrap();

    let statuses: Vec<AppointmentStatus> = changed_feed
      .appointments
      .iter()
      .map(|appointment| appointment.status)
      .collect();
    assert_eq!(
      ids(&changed_feed.appointments),
      vec![cancelled_id, rejected_id]
    );
    assert_eq!(
      statuses,
      vec![AppointmentStatus::Cancelled, AppointmentStatus::Rejected]
    );
    assert!(changed_feed.appointments[0].updated_at > approved_feed.appointments[0].updated_at);
  }

  #[sqlx::test]
  async fn copies_the_desktop_version_of_the_service_booked(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    sqlx::query("UPDATE service SET desktop_version_id = 12 WHERE id = $1")
      .bind(service_id)
      .execute(&pool)
      .await
      .unwrap();
    let (_, appointment_id) = requested(&pool, service_id, 24).await;
    sqlx::query("UPDATE service SET desktop_version_id = 13 WHERE id = $1")
      .bind(service_id)
      .execute(&pool)
      .await
      .unwrap();

    scheduler.approve(appointment_id, staff.id).await.unwrap();
    let feed = scheduler.changed_since(None).await.unwrap();

    assert_eq!(feed.appointments[0].desktop_version_id, Some(12));
  }
}
