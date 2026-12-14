//! Reorder list (SS-260): items and boxes to order. Read only.

use super::complete_service::{open, sql};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use ts_rs::TS;

/// Item or box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReorderKind {
  Item,
  ItemBox,
}

impl ReorderKind {
  /// Record table and vendor link table.
  fn tables(self) -> (&'static str, &'static str) {
    match self {
      ReorderKind::Item => ("item", "junc_item_vendor"),
      ReorderKind::ItemBox => ("item_box", "junc_item_box_vendor"),
    }
  }
}

/// Vendor link of a row.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReorderVendor {
  vendor_id: i64,
  name: String,
  /// Cost of one unit (or one box) from this vendor; empty on a link that
  /// migration made without a cost.
  cost: Option<f64>,
  vendor_sku: Option<String>,
}

/// An item or a box to order.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReorderRow {
  kind: ReorderKind,
  /// Id of item or box.
  id: i64,
  name: String,
  sku: Option<String>,
  /// Record stock; empty = 0.
  stock: i64,
  /// Parts that kits below zero need; always 0 for a box. Rules use
  /// `stock - kit_need`.
  kit_need: i64,
  threshold: Option<i64>,
  reason: ReorderReason,
  /// 1 or more.
  suggested_quantity: i64,
  preferred_vendor_id: Option<i64>,
  /// Preferred link first, then by vendor name.
  vendors: Vec<ReorderVendor>,
}

/// Items and boxes below zero, then those at or below their threshold; by
/// name in each part. A kit below zero gets no row: it adds its parts' need
/// to each part item.
#[tauri::command]
pub(crate) fn read_reorder_list() -> Result<Vec<ReorderRow>, String> {
  sql(reorder_rows(&open()?))
}

fn reorder_rows(connection: &Connection) -> rusqlite::Result<Vec<ReorderRow>> {
  let kit_need = kit_need(connection)?;
  let mut rows = Vec::new();
  for kind in [ReorderKind::Item, ReorderKind::ItemBox] {
    let (table, _) = kind.tables();
    let mut statement = connection.prepare(&format!(
      "SELECT id, name, sku, COALESCE(quantity, 0), low_stock_at FROM {table}"
    ))?;
    let records = statement.query_map((), |row| {
      Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
      ))
    })?;
    for record in records {
      let (id, name, sku, stock, threshold): (i64, String, Option<String>, i64, Option<i64>) =
        record?;
      let need = match kind {
        ReorderKind::Item => kit_need.get(&id).copied().unwrap_or(0),
        ReorderKind::ItemBox => 0,
      };
      let left = stock.saturating_sub(need);
      if let Some(reason) = reorder_reason(left, threshold) {
        let (vendors, preferred_vendor_id) = vendor_links(connection, kind, id)?;
        rows.push(ReorderRow {
          kind,
          id,
          name,
          sku,
          stock,
          kit_need: need,
          threshold,
          reason,
          suggested_quantity: suggested_quantity(left, threshold),
          preferred_vendor_id,
          vendors,
        });
      }
    }
  }
  rows.sort_by_cached_key(|row| (row.reason, row.name.to_lowercase(), row.kind, row.id));
  Ok(rows)
}

/// Need of each part item (by id) for kits with stock below zero. A part
/// with no quantity counts once, as in `held_stock`.
fn kit_need(connection: &Connection) -> rusqlite::Result<HashMap<i64, i64>> {
  let mut statement = connection.prepare(
    "SELECT line.item_id, SUM(-assembly.quantity * COALESCE(line.quantity, 1))
     FROM junc_assembly_item AS line JOIN assembly ON assembly.id = line.assembly_id
     WHERE assembly.quantity < 0 AND line.item_id IS NOT NULL
       AND COALESCE(line.quantity, 1) > 0
     GROUP BY line.item_id",
  )?;
  let needs = statement.query_map((), |row| Ok((row.get(0)?, row.get(1)?)))?;
  needs.collect()
}

/// Vendor links of a record, preferred first, and its preferred vendor id.
fn vendor_links(
  connection: &Connection,
  kind: ReorderKind,
  id: i64,
) -> rusqlite::Result<(Vec<ReorderVendor>, Option<i64>)> {
  let (table, link_table) = kind.tables();
  let mut statement = connection.prepare(&format!(
    "SELECT link.vendor_id, vendor.name, link.cost, link.vendor_sku, link.preferred
     FROM {link_table} AS link JOIN vendor ON vendor.id = link.vendor_id
     WHERE link.{table}_id = ?1
     ORDER BY link.preferred DESC, vendor.name COLLATE NOCASE, vendor.id"
  ))?;
  let mut vendors = Vec::new();
  let mut preferred_vendor_id = None;
  let links = statement.query_map((id,), |row| {
    Ok((
      ReorderVendor {
        vendor_id: row.get(0)?,
        name: row.get(1)?,
        cost: row.get(2)?,
        vendor_sku: row.get(3)?,
      },
      row.get::<_, bool>(4)?,
    ))
  })?;
  for link in links {
    let (vendor, preferred) = link?;
    if preferred {
      preferred_vendor_id = Some(vendor.vendor_id);
    }
    vendors.push(vendor);
  }
  Ok((vendors, preferred_vendor_id))
}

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
  use ReorderKind::{Item, ItemBox};
  use ReorderReason::{LowStock, NeededForOrders};

  #[test]
  fn reason_and_quantity_follow_plan_table() {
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
    assert_eq!(reorder_reason(0, Some(0)), Some(LowStock));
  }

  #[test]
  fn suggested_quantity_is_at_least_one() {
    assert_eq!(suggested_quantity(-1, None), 1);
    assert_eq!(suggested_quantity(10, Some(2)), 1);
    assert_eq!(suggested_quantity(i64::MIN, Some(i64::MAX)), i64::MAX);
  }

  /// Real schema with one record for each case of plan 010, step S2.
  fn database() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .pragma_update(None, "foreign_keys", true)
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(
        "INSERT INTO vendor (id, name) VALUES (1, 'Zed'), (2, 'acme');
         INSERT INTO item (id, name, sku, quantity, low_stock_at) VALUES
           (1, 'Pad', 'P-1', -3, NULL),
           (2, 'bolt', NULL, 5, 5),
           (3, 'Cable', NULL, 6, 5),
           (4, 'Disc', NULL, NULL, NULL),
           (5, 'Nut', NULL, 4, NULL),
           (6, 'Washer', NULL, 20, 5);
         INSERT INTO item_box (id, name, quantity, low_stock_at) VALUES
           (1, 'Pad box', -1, NULL),
           (2, 'Bolt box', 2, 2);
         INSERT INTO assembly (id, name, quantity) VALUES (1, 'Brake kit', -2), (2, 'Spare kit', 1);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
           (1, 5, 3), (1, 6, NULL), (2, 1, 2);
         INSERT INTO junc_item_vendor (item_id, vendor_id, cost, vendor_sku, preferred) VALUES
           (1, 2, 3.5, NULL, 0), (1, 1, 4.0, 'Z-1', 1);
         INSERT INTO junc_item_box_vendor (item_box_id, vendor_id, cost, preferred) VALUES
           (1, 2, 40.0, 1);",
      )
      .unwrap();
    connection
  }

  type Short = (ReorderKind, i64, ReorderReason, i64, i64, Option<i64>, i64);

  /// Kind, id, reason, stock, kit need, threshold, suggested quantity.
  fn short(rows: &[ReorderRow]) -> Vec<Short> {
    rows
      .iter()
      .map(|row| {
        (
          row.kind,
          row.id,
          row.reason,
          row.stock,
          row.kit_need,
          row.threshold,
          row.suggested_quantity,
        )
      })
      .collect()
  }

  #[test]
  fn rows_by_reason_then_name() {
    let rows = reorder_rows(&database()).unwrap();
    assert_eq!(
      short(&rows),
      vec![
        // Nut: 4 in stock, kit -2 x 3 needs 6.
        (Item, 5, NeededForOrders, 4, 6, None, 2),
        (Item, 1, NeededForOrders, -3, 0, None, 3),
        (ItemBox, 1, NeededForOrders, -1, 0, None, 1),
        (Item, 2, LowStock, 5, 0, Some(5), 1),
        (ItemBox, 2, LowStock, 2, 0, Some(2), 1),
      ]
    );
    // Not listed: Cable above threshold, Disc without stock and threshold,
    // Washer with enough stock after kit need 2, kits themselves.
    assert_eq!(rows[1].name, "Pad");
    assert_eq!(rows[1].sku.as_deref(), Some("P-1"));
  }

  #[test]
  fn vendor_links_preferred_first() {
    let rows = reorder_rows(&database()).unwrap();
    let pad = &rows[1];
    assert_eq!(pad.preferred_vendor_id, Some(1));
    assert_eq!(
      pad.vendors,
      vec![
        ReorderVendor {
          vendor_id: 1,
          name: "Zed".into(),
          cost: Some(4.0),
          vendor_sku: Some("Z-1".into()),
        },
        ReorderVendor {
          vendor_id: 2,
          name: "acme".into(),
          cost: Some(3.5),
          vendor_sku: None,
        },
      ]
    );
    let pad_box = &rows[2];
    assert_eq!(pad_box.preferred_vendor_id, Some(2));
    assert_eq!(pad_box.vendors[0].cost, Some(40.0));

    // Nut has no links.
    assert_eq!(rows[0].preferred_vendor_id, None);
    assert!(rows[0].vendors.is_empty());
  }

  #[test]
  fn kit_at_zero_or_above_adds_no_need() {
    let connection = database();
    connection
      .execute("UPDATE assembly SET quantity = 0 WHERE id = 1", ())
      .unwrap();
    let rows = reorder_rows(&connection).unwrap();
    assert!(rows.iter().all(|row| row.kit_need == 0));
    assert!(!rows.iter().any(|row| row.kind == Item && row.id == 5));
  }

  #[test]
  fn row_json_shape() {
    let rows = reorder_rows(&database()).unwrap();
    let json = serde_json::to_value(&rows[2]).unwrap();
    assert_eq!(json["kind"], "itemBox");
    assert_eq!(json["reason"], "neededForOrders");
    assert_eq!(json["suggestedQuantity"], 1);
    assert_eq!(json["vendors"][0]["vendorSku"], serde_json::Value::Null);
  }
}
