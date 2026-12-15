use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::appointments::AppointmentStatus;

/// What the desktop app or the customer learns about a request: right after
/// sending it
/// ([`AppointmentScheduler::request`](crate::appointments::AppointmentScheduler::request)),
/// when following up on it
/// ([`AppointmentScheduler::find_by_number`](crate::appointments::AppointmentScheduler::find_by_number),
/// [`AppointmentScheduler::find_for_customer`](crate::appointments::AppointmentScheduler::find_for_customer)),
/// and after cancelling it
/// ([`AppointmentScheduler::cancel`](crate::appointments::AppointmentScheduler::cancel)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, sqlx::FromRow, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppointmentRequestResult {
  pub appointment_number: String,
  pub date_occurring: DateTime<Utc>,

  pub status: AppointmentStatus,
  /// `None` unless the status is [`AppointmentStatus::Rejected`] and a reason
  /// was given.
  pub rejection_reason: Option<String>,
}
