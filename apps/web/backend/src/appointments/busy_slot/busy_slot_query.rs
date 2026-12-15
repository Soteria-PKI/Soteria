use chrono::{DateTime, Utc};
use serde::Deserialize;

/// The query string of `GET /api/public/services/{service_id}/busy`, such as
/// `?from=2030-01-01T05:00:00Z&to=2030-01-02T05:00:00Z`: the span in which to
/// list the [`BusySlot`](super::BusySlot)s.
#[derive(Debug, Clone, Deserialize)]
pub struct BusySlotQuery {
  pub from: DateTime<Utc>,
  pub to: DateTime<Utc>,
}
