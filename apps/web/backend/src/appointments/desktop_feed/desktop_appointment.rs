use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::{appointments::AppointmentStatus, customers::CustomerDetails};

/// An approved, rejected or cancelled appointment, as the desktop app copies
/// it. Part of a [`DesktopAppointmentFeed`](super::DesktopAppointmentFeed).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesktopAppointment {
  pub id: i64,
  pub appointment_number: String,
  /// Never [`AppointmentStatus::Pending`].
  pub status: AppointmentStatus,
  pub date_occurring: DateTime<Utc>,
  /// The desktop app's version of the service booked. `None` for a service
  /// made on the web, or booked before the desktop app sent it.
  pub desktop_version_id: Option<i64>,
  #[sqlx(flatten)]
  pub customer: CustomerDetails,
  /// When its status last changed.
  pub updated_at: DateTime<Utc>,
}
