use chrono::{DateTime, Utc};
use sqlx::PgConnection;

use super::AppointmentScheduler;
use crate::{
  appointments::{
    Appointment, AppointmentRejection, AppointmentStatus, ScheduleConflict, TimeSlot,
  },
  error::ApiError,
};

/// A pending appointment, locked until the end of the transaction deciding
/// on it.
struct LockedAppointment {
  service_id: i64,
  time_slot: TimeSlot,
}

impl AppointmentScheduler {
  /// Approves a pending appointment on behalf of `staff_account_id`.
  ///
  /// # Errors
  ///
  /// - [`ApiError::NotFound`] when no appointment has this id.
  /// - [`ScheduleConflict::AlreadyDecided`] when it isn't pending anymore.
  /// - [`ScheduleConflict::InThePast`] when its date has passed.
  /// - [`ScheduleConflict::OverlapsAppointment`], see
  ///   [`AppointmentScheduler::check_availability`].
  pub async fn approve(
    &self,
    appointment_id: i64,
    staff_account_id: i64,
  ) -> Result<Appointment, ApiError> {
    let mut transaction = self.pool.begin().await?;
    let appointment = Self::lock_pending(&mut transaction, appointment_id).await?;
    if appointment.time_slot.starts_at <= Utc::now() {
      return Err(ScheduleConflict::InThePast.into());
    }

    Self::check_availability(
      &mut transaction,
      appointment_id,
      appointment.service_id,
      appointment.time_slot,
    )
    .await?;

    sqlx::query(
      "UPDATE appointment SET status = 'approved', decided_by = $2, decided_at = now(), \
       updated_at = now() WHERE id = $1",
    )
    .bind(appointment_id)
    .bind(staff_account_id)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    self.find(appointment_id).await
  }

  /// Rejects a pending appointment on behalf of `staff_account_id`, with an
  /// optional reason (an empty one is left out).
  ///
  /// # Errors
  ///
  /// - [`ApiError::NotFound`] when no appointment has this id.
  /// - [`ScheduleConflict::AlreadyDecided`] when it isn't pending anymore.
  pub async fn reject(
    &self,
    appointment_id: i64,
    staff_account_id: i64,
    rejection: &AppointmentRejection,
  ) -> Result<Appointment, ApiError> {
    let reason = rejection
      .reason
      .as_deref()
      .map(str::trim)
      .filter(|reason| !reason.is_empty());

    let mut transaction = self.pool.begin().await?;
    Self::lock_pending(&mut transaction, appointment_id).await?;

    sqlx::query(
      "UPDATE appointment SET status = 'rejected', rejection_reason = $3, decided_by = $2, \
       decided_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(appointment_id)
    .bind(staff_account_id)
    .bind(reason)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await?;
    self.find(appointment_id).await
  }

  /// Checks that no other approved appointment for `service_id` shares time
  /// with `time_slot`.
  ///
  /// # Errors
  ///
  /// [`ScheduleConflict::OverlapsAppointment`] with the first appointment
  /// that does.
  pub async fn check_availability(
    connection: &mut PgConnection,
    appointment_id: i64,
    service_id: i64,
    time_slot: TimeSlot,
  ) -> Result<(), ApiError> {
    let overlapping_appointment_number =
      Self::find_overlapping_approved(connection, Some(appointment_id), service_id, time_slot)
        .await?;

    match overlapping_appointment_number {
      Some(appointment_number) => {
        Err(ScheduleConflict::OverlapsAppointment { appointment_number }.into())
      }
      None => Ok(()),
    }
  }

  /// The number of the first approved appointment for `service_id` that
  /// shares time with `time_slot`, other than `excluded_appointment_id`, or
  /// `None` when the time is free.
  /// Used by [`AppointmentScheduler::check_availability`] and
  /// [`AppointmentScheduler::request`].
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub(super) async fn find_overlapping_approved(
    connection: &mut PgConnection,
    excluded_appointment_id: Option<i64>,
    service_id: i64,
    time_slot: TimeSlot,
  ) -> Result<Option<String>, ApiError> {
    // An approved appointment overlaps when it starts before this one ends
    // and ends after this one starts, see `TimeSlot::overlaps`.
    let overlapping_appointment_number = sqlx::query_scalar(
      "SELECT a.appointment_number FROM appointment a JOIN service s ON s.id = a.service_id \
       WHERE a.service_id = $1 AND a.id IS DISTINCT FROM $2 AND a.status = 'approved' \
         AND a.date_occurring < $4 \
         AND a.date_occurring + make_interval(mins => s.duration_minutes) > $3 \
       ORDER BY a.date_occurring LIMIT 1",
    )
    .bind(service_id)
    .bind(excluded_appointment_id)
    .bind(time_slot.starts_at)
    .bind(time_slot.ends_at)
    .fetch_optional(&mut *connection)
    .await?;

    Ok(overlapping_appointment_number)
  }

  /// Locks the appointment and its service until the end of the transaction,
  /// so two staff members can't decide on it, or approve overlapping
  /// appointments of the same service, at the same time.
  ///
  /// # Errors
  ///
  /// - [`ApiError::NotFound`] when no appointment has this id.
  /// - [`ScheduleConflict::AlreadyDecided`] when it isn't pending anymore.
  async fn lock_pending(
    connection: &mut PgConnection,
    appointment_id: i64,
  ) -> Result<LockedAppointment, ApiError> {
    let row: Option<(AppointmentStatus, i64, DateTime<Utc>, i32)> = sqlx::query_as(
      "SELECT a.status, a.service_id, a.date_occurring, s.duration_minutes \
       FROM appointment a JOIN service s ON s.id = a.service_id \
       WHERE a.id = $1 FOR UPDATE OF a, s",
    )
    .bind(appointment_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((status, service_id, date_occurring, duration_minutes)) = row else {
      return Err(ApiError::NotFound("appointment"));
    };

    if status != AppointmentStatus::Pending {
      return Err(ScheduleConflict::AlreadyDecided { status }.into());
    }

    Ok(LockedAppointment {
      service_id,
      time_slot: TimeSlot::starting_at(date_occurring, duration_minutes),
    })
  }
}

#[cfg(test)]
mod tests {
  use sqlx::PgPool;

  use super::*;
  use crate::{staff::StaffRole, test_support::TestData};

  /// Requests an appointment `hours_from_now` for `service_id`, returning its id.
  async fn pending_appointment(pool: &PgPool, service_id: i64, hours_from_now: i64) -> i64 {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let result = scheduler
      .request(&TestData::request(service_id, hours_from_now))
      .await
      .unwrap();

    sqlx::query_scalar("SELECT id FROM appointment WHERE appointment_number = $1")
      .bind(result.appointment_number)
      .fetch_one(pool)
      .await
      .unwrap()
  }

  /// Creates an active service lasting `duration_minutes`, returning its id.
  async fn create_service(pool: &PgPool, duration_minutes: i32) -> i64 {
    TestData::new(pool.clone())
      .service(duration_minutes, true)
      .await
  }

  /// Requests one appointment per entry of `hours_from_now`, returning their
  /// ids in the same order.
  async fn pending_appointments<const COUNT: usize>(
    pool: &PgPool,
    service_id: i64,
    hours_from_now: [i64; COUNT],
  ) -> [i64; COUNT] {
    let mut appointment_ids = [0; COUNT];
    for (appointment_id, hours) in appointment_ids.iter_mut().zip(hours_from_now) {
      *appointment_id = pending_appointment(pool, service_id, hours).await;
    }

    appointment_ids
  }

  /// Approves the appointment as a new staff member.
  ///
  /// # Errors
  ///
  /// The same as [`AppointmentScheduler::approve`].
  async fn approve_as_staff(pool: &PgPool, appointment_id: i64) -> Result<Appointment, ApiError> {
    let staff = TestData::new(pool.clone()).staff(StaffRole::Internal).await;

    AppointmentScheduler::new(pool.clone())
      .approve(appointment_id, staff.id)
      .await
  }

  #[sqlx::test]
  async fn approves_and_records_who_decided(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let staff = TestData::new(pool.clone()).staff(StaffRole::Internal).await;

    let service_id = create_service(&pool, 60).await;
    let appointment_id = pending_appointment(&pool, service_id, 24).await;

    let appointment = scheduler.approve(appointment_id, staff.id).await.unwrap();

    assert_eq!(appointment.status, AppointmentStatus::Approved);
    assert_eq!(appointment.decided_by_username, Some(staff.username));
    assert!(appointment.decided_at.is_some());
  }

  #[sqlx::test]
  async fn refuses_to_approve_overlapping_appointments(pool: PgPool) {
    let service_id = create_service(&pool, 120).await;
    let other_service_id = create_service(&pool, 120).await;

    let [first_id, overlapping_id, later_id] =
      pending_appointments(&pool, service_id, [24, 25, 26]).await;
    let other_service_appointment_id = pending_appointment(&pool, other_service_id, 24).await;

    let first = approve_as_staff(&pool, first_id).await.unwrap();
    let overlapping_result = approve_as_staff(&pool, overlapping_id).await;
    let later_result = approve_as_staff(&pool, later_id).await;
    let other_service_result = approve_as_staff(&pool, other_service_appointment_id).await;

    assert!(matches!(
      overlapping_result,
      Err(ApiError::ScheduleConflict(ScheduleConflict::OverlapsAppointment { appointment_number }))
        if appointment_number == first.appointment_number
    ));
    assert!(later_result.is_ok());
    assert!(other_service_result.is_ok());
  }

  #[sqlx::test]
  async fn refuses_to_decide_on_a_cancelled_appointment(pool: PgPool) {
    let service_id = create_service(&pool, 60).await;
    let appointment_id = pending_appointment(&pool, service_id, 24).await;

    sqlx::query("UPDATE appointment SET status = 'cancelled' WHERE id = $1")
      .bind(appointment_id)
      .execute(&pool)
      .await
      .unwrap();

    let approval = approve_as_staff(&pool, appointment_id).await;

    assert!(matches!(
      approval,
      Err(ApiError::ScheduleConflict(
        ScheduleConflict::AlreadyDecided {
          status: AppointmentStatus::Cancelled
        }
      ))
    ));
  }

  #[sqlx::test]
  async fn rejects_with_a_reason_only_once(pool: PgPool) {
    let scheduler = AppointmentScheduler::new(pool.clone());
    let staff = TestData::new(pool.clone()).staff(StaffRole::Internal).await;

    let service_id = create_service(&pool, 60).await;
    let appointment_id = pending_appointment(&pool, service_id, 24).await;
    let rejection = AppointmentRejection {
      reason: Some(" Closed that day ".to_string()),
    };

    let appointment = scheduler
      .reject(appointment_id, staff.id, &rejection)
      .await
      .unwrap();
    let approval_after = scheduler.approve(appointment_id, staff.id).await;

    assert_eq!(appointment.status, AppointmentStatus::Rejected);
    assert_eq!(
      appointment.rejection_reason.as_deref(),
      Some("Closed that day")
    );
    assert!(matches!(
      approval_after,
      Err(ApiError::ScheduleConflict(
        ScheduleConflict::AlreadyDecided {
          status: AppointmentStatus::Rejected
        }
      ))
    ));
  }
}
