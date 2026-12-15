use serde::Serialize;
use ts_rs::TS;

use crate::appointments::AppointmentStatus;

/// Why an appointment can't be booked or decided on. Produced by
/// [`AppointmentScheduler`](super::AppointmentScheduler) and sent to clients
/// in [`ApiErrorBody::conflict`](crate::error::ApiErrorBody::conflict).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, thiserror::Error)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ScheduleConflict {
  /// The appointment's time has passed. Produced by
  /// [`AppointmentScheduler::request`](super::AppointmentScheduler::request)
  /// for a date that isn't in the future, by
  /// [`AppointmentScheduler::approve`](super::AppointmentScheduler::approve)
  /// when the date passed while the request was pending, and by
  /// [`AppointmentScheduler::cancel`](super::AppointmentScheduler::cancel)
  /// once the appointment has started.
  #[error("The appointment's date has already passed.")]
  InThePast,
  /// The service doesn't exist or was deactivated. Produced by
  /// [`AppointmentScheduler::request`](super::AppointmentScheduler::request).
  #[error("This service can't be booked.")]
  #[serde(rename_all = "camelCase")]
  ServiceUnavailable { service_id: i64 },
  /// Another approved appointment for the same service shares some of this
  /// one's time. Produced by
  /// [`AppointmentScheduler::check_availability`](super::AppointmentScheduler::check_availability),
  /// when approving.
  #[error("This overlaps appointment {appointment_number}, which is already approved.")]
  #[serde(rename_all = "camelCase")]
  OverlapsAppointment { appointment_number: String },
  /// The time is already taken by an approved appointment for the same
  /// service. Produced by
  /// [`AppointmentScheduler::request`](super::AppointmentScheduler::request).
  /// Unlike [`ScheduleConflict::OverlapsAppointment`], it doesn't name the
  /// other appointment, since customers see it.
  #[error("This time is already taken. Please choose another one.")]
  SlotTaken,
  /// The appointment isn't pending anymore, as someone already decided on it.
  /// Produced by
  /// [`AppointmentScheduler::approve`](super::AppointmentScheduler::approve)
  /// and [`AppointmentScheduler::reject`](super::AppointmentScheduler::reject).
  #[error("This appointment was already decided on.")]
  AlreadyDecided { status: AppointmentStatus },
  /// The appointment was rejected or already cancelled, so there is nothing
  /// to cancel. Produced by
  /// [`AppointmentScheduler::cancel`](super::AppointmentScheduler::cancel).
  #[error("This appointment can't be cancelled anymore.")]
  NotCancellable { status: AppointmentStatus },
}
