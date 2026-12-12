use chrono::{DateTime, TimeDelta, Utc};

use super::AppointmentScheduler;
use crate::{
  appointments::{
    Appointment, AppointmentLookup, AppointmentRequestResult, AppointmentStatus, BusySlot, TimeSlot,
  },
  error::ApiError,
};

/// The longest span [`AppointmentScheduler::busy_slots`] lists at once, so a
/// public call can't read the whole schedule.
const MAX_BUSY_SLOT_SPAN_DAYS: i64 = 7;

/// Selects the columns of an [`Appointment`], from `appointment a` joined to
/// its service `s`, its customer `c` and the staff account `d` that decided
/// on it. A macro so queries can add their own clauses with `concat!`.
macro_rules! select_appointment {
  () => {
    "SELECT a.id, a.appointment_number, \
       a.status, a.rejection_reason, a.decided_at, d.username AS decided_by_username, \
       a.date_taken, a.date_occurring, \
       a.date_occurring + make_interval(mins => s.duration_minutes) AS date_ending, \
       s.id AS service_id, s.name AS service_name, \
       c.name AS customer_name, c.email AS customer_email, c.phone_number AS customer_phone_number \
     FROM appointment a \
     JOIN service s ON s.id = a.service_id \
     JOIN customer c ON c.id = a.customer_id \
     LEFT JOIN staff_account d ON d.id = a.decided_by"
  };
}

impl AppointmentScheduler {
  /// Lists the appointments by date, only those with `status` when given.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub async fn list(
    &self,
    status: Option<AppointmentStatus>,
  ) -> Result<Vec<Appointment>, ApiError> {
    let appointments = sqlx::query_as(concat!(
      select_appointment!(),
      " WHERE $1::appointment_status IS NULL OR a.status = $1 ORDER BY a.date_occurring"
    ))
    .bind(status)
    .fetch_all(&self.pool)
    .await?;

    Ok(appointments)
  }

  /// # Errors
  ///
  /// [`ApiError::NotFound`] when no appointment has this id.
  pub async fn find(&self, appointment_id: i64) -> Result<Appointment, ApiError> {
    sqlx::query_as(concat!(select_appointment!(), " WHERE a.id = $1"))
      .bind(appointment_id)
      .fetch_optional(&self.pool)
      .await?
      .ok_or(ApiError::NotFound("appointment"))
  }

  /// Finds a request by the number given back to the desktop app.
  ///
  /// # Errors
  ///
  /// [`ApiError::NotFound`] when no appointment has this number.
  pub async fn find_by_number(
    &self,
    appointment_number: &str,
  ) -> Result<AppointmentRequestResult, ApiError> {
    sqlx::query_as(
      "SELECT appointment_number, date_occurring, status, rejection_reason \
       FROM appointment WHERE appointment_number = $1",
    )
    .bind(appointment_number)
    .fetch_optional(&self.pool)
    .await?
    .ok_or(ApiError::NotFound("appointment"))
  }

  /// Finds a request for a customer on the web portal's tracking page, by its
  /// number and the email it was requested with.
  ///
  /// # Errors
  ///
  /// [`ApiError::NotFound`] when no appointment has this number and email.
  /// A wrong email gives the same error as a wrong number, so it doesn't tell
  /// whether the number exists.
  pub async fn find_for_customer(
    &self,
    lookup: &AppointmentLookup,
  ) -> Result<AppointmentRequestResult, ApiError> {
    let lookup = lookup.normalized();

    sqlx::query_as(
      "SELECT a.appointment_number, a.date_occurring, a.status, a.rejection_reason \
       FROM appointment a JOIN customer c ON c.id = a.customer_id \
       WHERE a.appointment_number = $1 AND c.email = $2",
    )
    .bind(&lookup.appointment_number)
    .bind(&lookup.email)
    .fetch_optional(&self.pool)
    .await?
    .ok_or(ApiError::NotFound("appointment"))
  }

  /// Lists the times taken by approved appointments for `service_id` that
  /// share some time with `from` to `to`, for the web portal's booking page.
  ///
  /// # Errors
  ///
  /// [`ApiError::Validation`] when `to` isn't after `from`, or the span is
  /// longer than [`MAX_BUSY_SLOT_SPAN_DAYS`].
  pub async fn busy_slots(
    &self,
    service_id: i64,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
  ) -> Result<Vec<BusySlot>, ApiError> {
    let is_span_valid = from < to && to - from <= TimeDelta::days(MAX_BUSY_SLOT_SPAN_DAYS);
    if !is_span_valid {
      return Err(ApiError::Validation(format!(
        "The span must end after it starts and last at most {MAX_BUSY_SLOT_SPAN_DAYS} days."
      )));
    }

    let rows: Vec<(DateTime<Utc>, i32)> = sqlx::query_as(
      "SELECT a.date_occurring, s.duration_minutes \
       FROM appointment a JOIN service s ON s.id = a.service_id \
       WHERE a.service_id = $1 AND a.status = 'approved' \
         AND a.date_occurring < $3 \
         AND a.date_occurring + make_interval(mins => s.duration_minutes) > $2 \
       ORDER BY a.date_occurring",
    )
    .bind(service_id)
    .bind(from)
    .bind(to)
    .fetch_all(&self.pool)
    .await?;

    let busy_slots = rows
      .into_iter()
      .map(|(starts_at, duration_minutes)| {
        TimeSlot::starting_at(starts_at, duration_minutes).into()
      })
      .collect();
    Ok(busy_slots)
  }
}

#[cfg(test)]
mod tests {
  use sqlx::PgPool;

  use super::*;
  use crate::{staff::StaffRole, test_support::TestData};

  #[sqlx::test]
  async fn finds_for_a_customer_only_with_their_email(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let service_id = TestData::new(pool).service(60, true).await;
    let result = scheduler
      .request(&TestData::request(service_id, 24))
      .await
      .unwrap();
    let lookup = AppointmentLookup {
      appointment_number: result.appointment_number.to_lowercase(),
      email: " ADA@example.com".to_string(),
    };
    let wrong_email_lookup = AppointmentLookup {
      appointment_number: result.appointment_number.clone(),
      email: "eve@example.com".to_string(),
    };

    let found = scheduler.find_for_customer(&lookup).await.unwrap();
    let wrong_email_result = scheduler.find_for_customer(&wrong_email_lookup).await;

    assert_eq!(found, result);
    assert!(matches!(
      wrong_email_result,
      Err(ApiError::NotFound("appointment"))
    ));
  }

  #[sqlx::test]
  async fn lists_only_approved_busy_slots_in_the_span(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let test_data = TestData::new(pool.clone());
    let staff = test_data.staff(StaffRole::Internal).await;
    let service_id = test_data.service(60, true).await;
    let approved = scheduler
      .request(&TestData::request(service_id, 24))
      .await
      .unwrap();
    scheduler
      .request(&TestData::request(service_id, 30))
      .await
      .unwrap();
    let approved_id: i64 =
      sqlx::query_scalar("SELECT id FROM appointment WHERE appointment_number = $1")
        .bind(&approved.appointment_number)
        .fetch_one(&pool)
        .await
        .unwrap();
    scheduler.approve(approved_id, staff.id).await.unwrap();
    let from = Utc::now();

    let busy_slots = scheduler
      .busy_slots(service_id, from, from + TimeDelta::days(2))
      .await
      .unwrap();
    let too_long_result = scheduler
      .busy_slots(service_id, from, from + TimeDelta::days(8))
      .await;

    assert_eq!(
      busy_slots,
      vec![BusySlot {
        starts_at: approved.date_occurring,
        ends_at: approved.date_occurring + TimeDelta::minutes(60),
      }]
    );
    assert!(matches!(too_long_result, Err(ApiError::Validation(_))));
  }
}
