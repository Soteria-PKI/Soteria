use chrono::{DateTime, TimeDelta, Utc};

/// The span of time an appointment takes: from when it occurs, for its
/// service's duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSlot {
  pub starts_at: DateTime<Utc>,
  pub ends_at: DateTime<Utc>,
}

impl TimeSlot {
  pub fn starting_at(starts_at: DateTime<Utc>, duration_minutes: i32) -> Self {
    Self {
      starts_at,
      ends_at: starts_at + TimeDelta::minutes(i64::from(duration_minutes)),
    }
  }

  /// Whether the two slots share any time. Slots that only touch (one ends
  /// when the other starts) don't overlap.
  pub fn overlaps(&self, other: &TimeSlot) -> bool {
    self.starts_at < other.ends_at && other.starts_at < self.ends_at
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn slot(start_hour: u32, duration_minutes: i32) -> TimeSlot {
    let starts_at = DateTime::parse_from_rfc3339("2030-01-01T00:00:00Z")
      .unwrap()
      .to_utc()
      + TimeDelta::hours(i64::from(start_hour));

    TimeSlot::starting_at(starts_at, duration_minutes)
  }

  #[test]
  fn ends_after_its_duration() {
    let time_slot = slot(9, 90);

    assert_eq!(
      time_slot.ends_at - time_slot.starts_at,
      TimeDelta::minutes(90)
    );
  }

  #[test]
  fn overlaps_only_when_sharing_time() {
    assert!(slot(9, 120).overlaps(&slot(10, 60)));
    assert!(slot(10, 60).overlaps(&slot(9, 120)));
    assert!(!slot(9, 60).overlaps(&slot(10, 60)));
    assert!(!slot(10, 60).overlaps(&slot(9, 60)));
  }
}
