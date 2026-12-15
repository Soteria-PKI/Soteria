use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use super::DesktopAppointment;

/// The answer of `GET /api/desktop/appointments`
/// ([`AppointmentScheduler::changed_since`](crate::appointments::AppointmentScheduler::changed_since)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesktopAppointmentFeed {
  /// Ordered by [`DesktopAppointment::updated_at`].
  pub appointments: Vec<DesktopAppointment>,
  /// The server's time when the appointments were read: the `since` of the
  /// next sync, so no change is missed.
  pub now: DateTime<Utc>,
}
