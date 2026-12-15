use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use super::AppointmentStatus;

/// An appointment as staff see it in the web portal, with its service and
/// customer. Read by
/// [`AppointmentScheduler::list`](super::AppointmentScheduler::list) and
/// [`AppointmentScheduler::find`](super::AppointmentScheduler::find).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Appointment {
  pub id: i64,
  pub appointment_number: String,

  pub status: AppointmentStatus,
  /// Set when the status is [`AppointmentStatus::Rejected`] and a reason
  /// was given.
  pub rejection_reason: Option<String>,
  /// `None` until a staff member approves or rejects the appointment.
  pub decided_at: Option<DateTime<Utc>>,
  /// `None` in the same cases as [`Appointment::decided_at`].
  pub decided_by_username: Option<String>,

  /// When the request was received.
  pub date_taken: DateTime<Utc>,
  pub date_occurring: DateTime<Utc>,
  /// When the appointment ends, from its service's duration.
  pub date_ending: DateTime<Utc>,

  pub service_id: i64,
  pub service_name: String,

  pub customer_name: String,
  pub customer_email: String,
  /// `None` when the customer didn't give one.
  pub customer_phone_number: Option<String>,
}
