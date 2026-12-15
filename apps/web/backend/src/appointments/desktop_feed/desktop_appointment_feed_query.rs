use chrono::{DateTime, Utc};
use serde::Deserialize;

/// The query string of `GET /api/desktop/appointments`, such as
/// `?since=2026-12-14T15:00:00Z`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DesktopAppointmentFeedQuery {
  /// The [`DesktopAppointmentFeed::now`](super::DesktopAppointmentFeed::now)
  /// of the last sync; every appointment when left out.
  pub since: Option<DateTime<Utc>>,
}
