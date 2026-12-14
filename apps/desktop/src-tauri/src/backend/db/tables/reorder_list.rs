//! Reorder list (SS-260): items and boxes to order. Read only.

use serde::Serialize;
use ts_rs::TS;

/// Why a record is on reorder list. Frontend shows "Needed for SO's" and
/// "Low stock".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReorderReason {
  /// Stock below zero: service orders took more than there is.
  NeededForOrders,
  /// Stock at or below its low-stock threshold.
  LowStock,
}

/// Reason for a row with this stock and threshold; `None` = no row.
fn reorder_reason(stock: i64, threshold: Option<i64>) -> Option<ReorderReason> {
  if stock < 0 {
    return Some(ReorderReason::NeededForOrders);
  }
  match threshold {
    Some(threshold) if stock <= threshold => Some(ReorderReason::LowStock),
    _ => None,
  }
}

/// Quantity that brings stock back up to threshold (empty = 0), at least 1.
fn suggested_quantity(stock: i64, threshold: Option<i64>) -> i64 {
  threshold.unwrap_or(0).saturating_sub(stock).max(1)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn reason_and_quantity_follow_plan_table() {
    use ReorderReason::{LowStock, NeededForOrders};
    // (stock, threshold, reason, suggested quantity when a row exists)
    let cases = [
      (-3, None, Some(NeededForOrders), 3),
      (-3, Some(5), Some(NeededForOrders), 8),
      (2, Some(5), Some(LowStock), 3),
      (5, Some(5), Some(LowStock), 1),
      (0, None, None, 1),
      (6, Some(5), None, 1),
    ];
    for (stock, threshold, reason, quantity) in cases {
      assert_eq!(
        reorder_reason(stock, threshold),
        reason,
        "{stock} {threshold:?}"
      );
      assert_eq!(
        suggested_quantity(stock, threshold),
        quantity,
        "{stock} {threshold:?}"
      );
    }
  }

  #[test]
  fn below_zero_wins_over_threshold() {
    // A threshold below zero: stock -1 is still needed for orders.
    assert_eq!(
      reorder_reason(-1, Some(-1)),
      Some(ReorderReason::NeededForOrders)
    );
    assert_eq!(reorder_reason(0, Some(0)), Some(ReorderReason::LowStock));
  }

  #[test]
  fn suggested_quantity_is_at_least_one() {
    assert_eq!(suggested_quantity(-1, None), 1);
    assert_eq!(suggested_quantity(10, Some(2)), 1);
    assert_eq!(suggested_quantity(i64::MIN, Some(i64::MAX)), i64::MAX);
  }
}
