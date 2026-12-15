use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where an appointment is in its review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, TS)]
#[sqlx(type_name = "appointment_status", rename_all = "lowercase")]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum AppointmentStatus {
  /// Waiting for a staff member. Every request from the desktop app starts
  /// here ([`AppointmentScheduler::request`](super::AppointmentScheduler::request)).
  Pending,
  /// Accepted by a staff member
  /// ([`AppointmentScheduler::approve`](super::AppointmentScheduler::approve)).
  Approved,
  /// Refused by a staff member, possibly with a reason
  /// ([`AppointmentScheduler::reject`](super::AppointmentScheduler::reject)).
  Rejected,
  /// Cancelled by the customer from the web portal's public pages, before it
  /// happened
  /// ([`AppointmentScheduler::cancel`](super::AppointmentScheduler::cancel)).
  Cancelled,
}
