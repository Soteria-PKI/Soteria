use chrono::{DateTime, Utc};
use serde::Serialize;
use ts_rs::TS;

use crate::appointments::TimeSlot;

/// A span of time already taken by an approved appointment, shown on the web
/// portal's booking page so customers pick another time. Listed by
/// [`AppointmentScheduler::busy_slots`](crate::appointments::AppointmentScheduler::busy_slots).
/// It leaves out which appointment it is, since anyone can read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BusySlot {
  pub starts_at: DateTime<Utc>,
  pub ends_at: DateTime<Utc>,
}

impl From<TimeSlot> for BusySlot {
  fn from(time_slot: TimeSlot) -> Self {
    Self {
      starts_at: time_slot.starts_at,
      ends_at: time_slot.ends_at,
    }
  }
}
