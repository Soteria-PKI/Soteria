//! Reorder list (SS-260): items and boxes to order. Read only.
//!
//! SS-263: open purchase orders (Pending, In Transit) that arrive in time
//! count as "on order". Needs are lines of "En cours" service orders: stock
//! that they took covers their parts, so a row explains its shortage by them.

use super::complete_purchase_order::STATUS_FINISHED as PO_FINISHED;
use super::complete_service::{open, sql};
use super::complete_service_order::STATUS_IN_PROGRESS;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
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

/// Source of a needed-by date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NeedDateSource {
  /// `date_occurring` of appointment of service order.
  Appointment,
  /// `date_due` of service order minus 2 days.
  DueDate,
  /// No appointment and no due date: today.
  NoDate,
}

/// Quantity that one "En cours" service order needs of a row.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReorderNeed {
  /// Id of service order; it is also its number ("SO #13").
  service_order_id: i64,
  /// YYYY-MM-DD.
  needed_by: String,
  date_source: NeedDateSource,
  quantity: i64,
}

/// A line of an open purchase order (Pending or In Transit) for a row.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReorderOnOrder {
  purchase_order_id: i64,
  /// Order number, for example "PO-2026-006".
  order_id: String,
  /// Expected arrival (YYYY-MM-DD); empty never counts.
  arrival_date: Option<String>,
  quantity: i64,
  /// Part of `quantity` that needs take: it arrives in time for them.
  counted_quantity: i64,
  status: OnOrderStatus,
}

/// What an open order line does for needs of its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum OnOrderStatus {
  /// Needs take some of it (`counted_quantity > 0`).
  Counts,
  /// Arrives in time, but stock and earlier orders already cover needs.
  Extra,
  /// Arrives after every need that stays short.
  TooLate,
  /// No arrival date: never counts.
  NoDate,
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
  /// Larger of `shortage` and threshold minus (stock - kit need + on
  /// order); 1 or more.
  suggested_quantity: i64,
  preferred_vendor_id: Option<i64>,
  /// Preferred link first, then by vendor name.
  vendors: Vec<ReorderVendor>,
  /// By needed-by date, then service order. Their sum plus
  /// `stock - kit_need` is stock before these orders took it.
  needs: Vec<ReorderNeed>,
  /// By arrival date (none last), then purchase order.
  open_orders: Vec<ReorderOnOrder>,
  /// Sum of `quantity` of `open_orders` with an arrival date.
  on_order: i64,
  /// What needs (and stock below zero that no need explains, needed
  /// today) still miss after open orders that arrive in time.
  shortage: i64,
  /// No shortage, and on order brings row out of its reason: nothing left
  /// to order.
  covered: bool,
}

/// Items and boxes below zero, then those at or below their threshold; by
/// name in each part. A kit below zero gets no row: it adds its parts' need
/// to each part item. Covered rows are in list too; archived records are not
/// (SS-264).
#[tauri::command]
pub(crate) fn read_reorder_list() -> Result<Vec<ReorderRow>, String> {
  let connection = open()?;
  let today: String =
    sql(connection.query_row("SELECT date('now', 'localtime')", (), |row| row.get(0)))?;
  sql(reorder_rows(&connection, &today))
}

fn reorder_rows(connection: &Connection, today: &str) -> rusqlite::Result<Vec<ReorderRow>> {
  let kit_need = kit_need(connection)?;
  let mut needs = item_needs(connection, today)?;
  let mut rows = Vec::new();
  for kind in [ReorderKind::Item, ReorderKind::ItemBox] {
    let (table, _) = kind.tables();
    let mut orders = open_orders(connection, kind)?;
    let mut statement = connection.prepare(&format!(
      "SELECT id, name, sku, COALESCE(quantity, 0), low_stock_at FROM {table} WHERE archived = 0"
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
        let row_needs = match kind {
          ReorderKind::Item => needs.remove(&id).unwrap_or_default(),
          ReorderKind::ItemBox => Vec::new(),
        };
        let mut open_orders = orders.remove(&id).unwrap_or_default();
        let prediction = predict(left, threshold, today, &row_needs, &mut open_orders);
        rows.push(ReorderRow {
          kind,
          id,
          name,
          sku,
          stock,
          kit_need: need,
          threshold,
          reason,
          suggested_quantity: prediction.suggested_quantity,
          preferred_vendor_id,
          vendors,
          needs: row_needs,
          open_orders,
          on_order: prediction.on_order,
          shortage: prediction.shortage,
          covered: prediction.covered,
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

/// Needed-by date of a service order and its source: appointment date, else
/// due date minus 2 days, else today.
fn needed_by(
  appointment: Option<String>,
  due_minus_two: Option<String>,
  today: &str,
) -> (String, NeedDateSource) {
  match (appointment, due_minus_two) {
    (Some(date), _) => (date, NeedDateSource::Appointment),
    (None, Some(date)) => (date, NeedDateSource::DueDate),
    (None, None) => (today.to_string(), NeedDateSource::NoDate),
  }
}

/// Lines of "En cours" service orders for `record` ("item" or "assembly"), as
/// (record id, need). A service line (SS-266) needs each item or kit part of
/// its version: part quantity × line quantity.
fn order_lines(
  connection: &Connection,
  record: &str,
  today: &str,
) -> rusqlite::Result<Vec<(i64, ReorderNeed)>> {
  // date() gives NULL for a due date that is not a date.
  let mut statement = connection.prepare(&format!(
    "SELECT line.{record}_id, line.service_order_id, line.quantity,
       NULLIF(appointment.date_occurring, ''), date(service_order.date_due, '-2 days')
     FROM (SELECT {record}_id, service_order_id, quantity FROM junc_service_order_{record}
           UNION ALL
           SELECT part.{record}_id, service_line.service_order_id,
             part.quantity * service_line.quantity
           FROM junc_service_order_service AS service_line
           JOIN junc_service_{record} AS part ON part.service_id = service_line.service_id)
       AS line
     JOIN service_order ON service_order.id = line.service_order_id
     LEFT JOIN appointment ON appointment.service_order_id = service_order.id
     WHERE service_order.status_id = ?1 AND line.quantity > 0"
  ))?;
  let lines = statement.query_map((STATUS_IN_PROGRESS,), |row| {
    let (needed_by, date_source) = needed_by(row.get(3)?, row.get(4)?, today);
    Ok((
      row.get(0)?,
      ReorderNeed {
        service_order_id: row.get(1)?,
        needed_by,
        date_source,
        quantity: row.get(2)?,
      },
    ))
  })?;
  let mut lines = lines.collect::<rusqlite::Result<Vec<_>>>()?;
  lines.sort_by(|(_, a), (_, b)| need_order(a, b));
  Ok(lines)
}

/// Earliest need first.
fn need_order(a: &ReorderNeed, b: &ReorderNeed) -> std::cmp::Ordering {
  (&a.needed_by, a.service_order_id).cmp(&(&b.needed_by, b.service_order_id))
}

/// Needs of each item (by id), one for each service order. An item line
/// needs its quantity. A kit line needs parts only for kits that kit stock
/// does not cover (kit stock covers earliest lines first), as in `kit_need`.
fn item_needs(
  connection: &Connection,
  today: &str,
) -> rusqlite::Result<HashMap<i64, Vec<ReorderNeed>>> {
  // item id -> service order id -> need
  let mut needs: HashMap<i64, BTreeMap<i64, ReorderNeed>> = HashMap::new();
  let mut add = |item_id: i64, need: ReorderNeed| {
    needs
      .entry(item_id)
      .or_default()
      .entry(need.service_order_id)
      .and_modify(|sum| sum.quantity = sum.quantity.saturating_add(need.quantity))
      .or_insert(need);
  };

  for (item_id, need) in order_lines(connection, "item", today)? {
    add(item_id, need);
  }

  let mut kits: HashMap<i64, Vec<ReorderNeed>> = HashMap::new();
  for (kit_id, need) in order_lines(connection, "assembly", today)? {
    kits.entry(kit_id).or_default().push(need);
  }
  let mut statement = connection.prepare(
    "SELECT assembly.id, assembly.quantity, line.item_id, COALESCE(line.quantity, 1)
     FROM assembly JOIN junc_assembly_item AS line ON line.assembly_id = assembly.id
     WHERE assembly.quantity < 0 AND line.item_id IS NOT NULL
       AND COALESCE(line.quantity, 1) > 0",
  )?;
  let parts = statement.query_map((), |row| {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
  })?;
  for part in parts {
    let (kit_id, kit_stock, item_id, per_kit): (i64, i64, i64, i64) = part?;
    let lines = kits.get(&kit_id).map(Vec::as_slice).unwrap_or_default();
    let before = lines
      .iter()
      .fold(kit_stock, |sum, line| sum.saturating_add(line.quantity));
    let mut short: Vec<i64> = lines.iter().map(|line| line.quantity).collect();
    cover(before, &mut short);
    for (line, kits_short) in lines.iter().zip(short) {
      if kits_short > 0 {
        add(
          item_id,
          ReorderNeed {
            quantity: kits_short.saturating_mul(per_kit),
            ..line.clone()
          },
        );
      }
    }
  }

  Ok(
    needs
      .into_iter()
      .map(|(item_id, by_order)| {
        let mut list: Vec<ReorderNeed> = by_order.into_values().collect();
        list.sort_by(need_order);
        (item_id, list)
      })
      .collect(),
  )
}

/// Lines of open purchase orders for records of `kind`, by record id; each
/// list by arrival date (none last), then purchase order. A received order
/// is Finished, so its lines are not here.
fn open_orders(
  connection: &Connection,
  kind: ReorderKind,
) -> rusqlite::Result<HashMap<i64, Vec<ReorderOnOrder>>> {
  let (table, _) = kind.tables();
  let mut statement = connection.prepare(&format!(
    "SELECT line.{table}_id, purchase_order.id, purchase_order.order_id,
       NULLIF(purchase_order.arrival_date, ''), line.quantity
     FROM junc_purchase_order_{table} AS line
     JOIN purchase_order ON purchase_order.id = line.purchase_order_id
     WHERE purchase_order.status_id <> ?1 AND line.quantity > 0
     ORDER BY NULLIF(purchase_order.arrival_date, '') IS NULL,
       NULLIF(purchase_order.arrival_date, ''), purchase_order.id"
  ))?;
  let lines = statement.query_map((PO_FINISHED,), |row| {
    Ok((
      row.get(0)?,
      ReorderOnOrder {
        purchase_order_id: row.get(1)?,
        order_id: row.get(2)?,
        arrival_date: row.get(3)?,
        quantity: row.get(4)?,
        counted_quantity: 0,
        status: OnOrderStatus::NoDate,
      },
    ))
  })?;
  let mut orders: HashMap<i64, Vec<ReorderOnOrder>> = HashMap::new();
  for line in lines {
    let (id, order) = line?;
    orders.entry(id).or_default().push(order);
  }
  Ok(orders)
}

/// `stock` covers earliest of `short` first; each value becomes what is
/// still short. Stock below zero covers nothing.
fn cover(stock: i64, short: &mut [i64]) {
  let mut left = stock.max(0);
  for quantity in short.iter_mut() {
    let used = left.min(*quantity);
    *quantity -= used;
    left -= used;
  }
}

/// Predicted numbers of a row.
struct Prediction {
  on_order: i64,
  shortage: i64,
  suggested_quantity: i64,
  covered: bool,
}

/// `left` = stock - kit need, after `needs` took it. Shortage = what needs
/// still miss after open orders in time; threshold part = threshold -
/// (`left` + every dated open order). Suggested = larger of both, 1 or more.
fn predict(
  left: i64,
  threshold: Option<i64>,
  today: &str,
  needs: &[ReorderNeed],
  orders: &mut [ReorderOnOrder],
) -> Prediction {
  let before_needs = needs
    .iter()
    .fold(left, |sum, need| sum.saturating_add(need.quantity));
  let shortage = count_on_order(before_needs, today, needs, orders);
  let on_order = orders
    .iter()
    .filter(|order| order.arrival_date.is_some())
    .fold(0, |sum: i64, order| sum.saturating_add(order.quantity));
  let expected = left.saturating_add(on_order);
  Prediction {
    on_order,
    shortage,
    suggested_quantity: suggested_quantity(expected, threshold).max(shortage),
    // At threshold is still low stock, as in `reorder_reason`.
    covered: shortage <= 0 && reorder_reason(expected, threshold).is_none(),
  }
}

/// Sets what needs take of each open order line and returns what they still
/// miss. `stock` = stock before `needs` took it (sorted earliest first);
/// `orders` are in arrival order. Stock below zero is a need dated `today`,
/// as for an order with no date. Stock covers earliest needs, then each
/// dated order covers needs whose date is on or after its arrival, earliest
/// need first.
fn count_on_order(
  stock: i64,
  today: &str,
  needs: &[ReorderNeed],
  orders: &mut [ReorderOnOrder],
) -> i64 {
  let mut dates: Vec<&str> = needs.iter().map(|need| need.needed_by.as_str()).collect();
  let mut short: Vec<i64> = needs.iter().map(|need| need.quantity).collect();
  if stock < 0 {
    // No "En cours" line explains it: hand edit, Fini order, box, kit.
    let at = dates.partition_point(|date| *date <= today);
    dates.insert(at, today);
    short.insert(at, stock.saturating_neg());
  }
  cover(stock, &mut short);
  for order in orders.iter_mut() {
    order.counted_quantity = 0;
    if let Some(arrival) = &order.arrival_date {
      let mut left = order.quantity;
      for (date, quantity) in dates.iter().zip(short.iter_mut()) {
        if *date >= arrival.as_str() {
          let used = left.min(*quantity);
          *quantity -= used;
          left -= used;
        }
      }
      order.counted_quantity = order.quantity - left;
    }
  }
  let shortage = short
    .iter()
    .fold(0, |sum: i64, quantity| sum.saturating_add(*quantity));
  for order in orders.iter_mut() {
    order.status = match order.arrival_date {
      None => OnOrderStatus::NoDate,
      Some(_) if order.counted_quantity > 0 => OnOrderStatus::Counts,
      // Needs take none of it, so each need still short is before arrival.
      Some(_) if shortage > 0 => OnOrderStatus::TooLate,
      Some(_) => OnOrderStatus::Extra,
    };
  }
  shortage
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

  const TODAY: &str = "2026-12-14";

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
    let rows = reorder_rows(&database(), TODAY).unwrap();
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
    let rows = reorder_rows(&database(), TODAY).unwrap();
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
    let rows = reorder_rows(&connection, TODAY).unwrap();
    assert!(rows.iter().all(|row| row.kit_need == 0));
    assert!(!rows.iter().any(|row| row.kind == Item && row.id == 5));
  }

  /// SS-264: archived items and boxes get no row, even below zero.
  #[test]
  fn archived_records_are_left_out() {
    let connection = database();
    connection
      .execute_batch(
        "UPDATE item SET archived = 1 WHERE id IN (1, 2);
         UPDATE item_box SET archived = 1 WHERE id = 1;",
      )
      .unwrap();
    let rows = reorder_rows(&connection, TODAY).unwrap();
    let keys: Vec<(ReorderKind, i64)> = rows.iter().map(|row| (row.kind, row.id)).collect();
    assert_eq!(keys, vec![(Item, 5), (ItemBox, 2)]);
  }

  #[test]
  fn row_json_shape() {
    let rows = reorder_rows(&database(), TODAY).unwrap();
    let json = serde_json::to_value(&rows[2]).unwrap();
    assert_eq!(json["kind"], "itemBox");
    assert_eq!(json["reason"], "neededForOrders");
    assert_eq!(json["suggestedQuantity"], 1);
    assert_eq!(json["vendors"][0]["vendorSku"], serde_json::Value::Null);
  }

  // ---- SS-263: needs and on order ----------------------------------------

  fn need(service_order_id: i64, needed_by: &str, quantity: i64) -> ReorderNeed {
    ReorderNeed {
      service_order_id,
      needed_by: needed_by.into(),
      date_source: NeedDateSource::Appointment,
      quantity,
    }
  }

  fn order(purchase_order_id: i64, arrival_date: Option<&str>, quantity: i64) -> ReorderOnOrder {
    ReorderOnOrder {
      purchase_order_id,
      order_id: format!("PO-2026-{purchase_order_id:03}"),
      arrival_date: arrival_date.map(Into::into),
      quantity,
      counted_quantity: 0,
      status: OnOrderStatus::NoDate,
    }
  }

  /// Counted quantity of each order after `count_on_order`.
  fn counted(stock: i64, needs: &[ReorderNeed], orders: Vec<ReorderOnOrder>) -> Vec<i64> {
    counted_and_status(stock, needs, orders)
      .into_iter()
      .map(|(quantity, _)| quantity)
      .collect()
  }

  fn counted_and_status(
    stock: i64,
    needs: &[ReorderNeed],
    mut orders: Vec<ReorderOnOrder>,
  ) -> Vec<(i64, OnOrderStatus)> {
    count_on_order(stock, TODAY, needs, &mut orders);
    for order in &orders {
      assert_eq!(
        order.status == OnOrderStatus::Counts,
        order.counted_quantity > 0
      );
    }
    orders
      .iter()
      .map(|order| (order.counted_quantity, order.status))
      .collect()
  }

  #[test]
  fn status_tells_extra_from_too_late() {
    use OnOrderStatus::{Counts, Extra, NoDate, TooLate};
    // Stock covers SO 13: PO 6 arrives in time but is not needed.
    let needs = [need(13, "2026-12-18", 4)];
    let orders = vec![order(6, Some("2026-12-16"), 3), order(7, None, 2)];
    assert_eq!(
      counted_and_status(4, &needs, orders),
      [(0, Extra), (0, NoDate)]
    );
    // PO 6 covers SO 13, PO 7 is extra: no need stays short.
    let orders = vec![
      order(6, Some("2026-12-16"), 4),
      order(7, Some("2026-12-17"), 2),
    ];
    assert_eq!(
      counted_and_status(0, &needs, orders),
      [(4, Counts), (0, Extra)]
    );
    // SO 13 stays short and PO 6 arrives after it.
    let orders = vec![order(6, Some("2026-12-19"), 4)];
    assert_eq!(counted_and_status(0, &needs, orders), [(0, TooLate)]);
    // Low stock row without needs: every dated order is extra.
    let orders = vec![order(6, Some("2027-03-01"), 3)];
    assert_eq!(counted_and_status(3, &[], orders), [(0, Extra)]);
  }

  #[test]
  fn needed_by_prefers_appointment_then_due_date_then_today() {
    let date = |text: &str| Some(text.to_string());
    assert_eq!(
      needed_by(date("2026-12-18"), date("2026-12-20"), TODAY),
      ("2026-12-18".into(), NeedDateSource::Appointment)
    );
    assert_eq!(
      needed_by(None, date("2026-12-20"), TODAY),
      ("2026-12-20".into(), NeedDateSource::DueDate)
    );
    assert_eq!(
      needed_by(None, None, TODAY),
      (TODAY.into(), NeedDateSource::NoDate)
    );
  }

  #[test]
  fn cover_takes_earliest_first() {
    let mut short = [4, 2, 3];
    cover(5, &mut short);
    assert_eq!(short, [0, 1, 3]);
    let mut short = [4];
    cover(-2, &mut short);
    assert_eq!(short, [4]);
  }

  #[test]
  fn order_in_time_counts_and_late_order_does_not() {
    let needs = [need(13, "2026-12-18", 4)];
    // Arrival on needed-by date counts.
    assert_eq!(
      counted(0, &needs, vec![order(6, Some("2026-12-18"), 4)]),
      [4]
    );
    assert_eq!(
      counted(0, &needs, vec![order(6, Some("2026-12-19"), 4)]),
      [0]
    );
    assert_eq!(counted(0, &needs, vec![order(6, None, 4)]), [0]);
  }

  #[test]
  fn earliest_need_is_covered_first() {
    // Stock 2 covers half of SO 13. PO 6 gives 2 to SO 13 and 1 to SO 15;
    // PO 7 gives last 1 to SO 15. PO 8 without date never counts.
    let needs = [need(13, "2026-12-18", 4), need(15, "2026-12-20", 2)];
    let orders = vec![
      order(6, Some("2026-12-16"), 3),
      order(7, Some("2026-12-19"), 2),
      order(8, None, 5),
    ];
    assert_eq!(counted(2, &needs, orders), [3, 1, 0]);
  }

  #[test]
  fn while_a_need_is_short_only_parts_in_time_count() {
    // SO 13 stays short: PO 6 arrives too late for it, so only 2 for SO 15
    // count; rest of PO 6 and all of PO 7 do not.
    let needs = [need(13, "2026-12-18", 4), need(15, "2026-12-30", 2)];
    let orders = vec![
      order(6, Some("2026-12-20"), 10),
      order(7, Some("2026-12-31"), 5),
    ];
    assert_eq!(counted(0, &needs, orders), [2, 0]);
  }

  #[test]
  fn needs_take_nothing_when_stock_covers_them() {
    let orders = vec![order(6, Some("2027-03-01"), 3), order(7, None, 2)];
    assert_eq!(counted(3, &[], orders), [0, 0]);
    let orders = vec![order(6, Some("2027-03-01"), 3)];
    assert_eq!(counted(10, &[need(13, TODAY, 4)], orders), [0]);
  }

  /// (on order, shortage, suggested quantity, covered) of `predict`.
  fn predicted(
    left: i64,
    threshold: Option<i64>,
    needs: &[ReorderNeed],
    mut orders: Vec<ReorderOnOrder>,
  ) -> (i64, i64, i64, bool) {
    let p = predict(left, threshold, TODAY, needs, &mut orders);
    (p.on_order, p.shortage, p.suggested_quantity, p.covered)
  }

  #[test]
  fn low_stock_counts_every_dated_order() {
    // Stock 3, threshold 4: dated PO 6 brings it to 6; PO 7 has no date.
    let orders = vec![order(6, Some("2027-03-01"), 3), order(7, None, 2)];
    assert_eq!(predicted(3, Some(4), &[], orders), (3, 0, 1, true));
    // At threshold is not covered.
    let orders = vec![order(6, Some("2027-03-01"), 1)];
    assert_eq!(predicted(3, Some(4), &[], orders), (1, 0, 1, false));
  }

  #[test]
  fn shortage_wins_over_surplus_of_late_order() {
    // Scenario A: needs 4 today, threshold 4, PO 20 tomorrow. Threshold
    // part 4 - (-4 + 20) is below 0; 4 still miss today.
    let needs = [need(13, TODAY, 4)];
    let orders = vec![order(6, Some("2026-12-15"), 20)];
    assert_eq!(predicted(-4, Some(4), &needs, orders), (20, 4, 4, false));
  }

  #[test]
  fn surplus_of_order_counts_for_threshold_while_a_need_stays_short() {
    // Scenario B: need 4 by Dec 10 (past), need 2 by Dec 30, PO 10 Dec 16.
    // PO gives 2 to SO 15; SO 13 misses 4. Threshold part 4 - (-6 + 10) = 0.
    let needs = [need(13, "2026-12-10", 4), need(15, "2026-12-30", 2)];
    let orders = || vec![order(6, Some("2026-12-16"), 10)];
    assert_eq!(counted(0, &needs, orders()), [2]);
    assert_eq!(predicted(-6, Some(4), &needs, orders()), (10, 4, 4, false));
    // Threshold 9: threshold part 5 is larger than shortage 4.
    assert_eq!(predicted(-6, Some(9), &needs, orders()), (10, 4, 5, false));
  }

  #[test]
  fn shortage_no_need_explains_is_needed_today() {
    // Stock -3 with no need: only an order arriving today counts.
    let orders = vec![order(6, Some(TODAY), 2), order(7, Some("2026-12-15"), 5)];
    assert_eq!(counted(-3, &[], orders), [2, 0]);
    // Need of SO 13 takes PO 6; 3 needed today stay short.
    let needs = [need(13, "2026-12-20", 2)];
    let orders = vec![order(6, Some("2026-12-16"), 4)];
    assert_eq!(counted(-3, &needs, orders), [2]);
  }

  #[test]
  fn hand_edited_stock_below_zero_is_not_covered_by_later_order() {
    // Pad: stock -3 from a hand edit, no "En cours" line.
    let connection = database();
    connection
      .execute_batch(
        "INSERT INTO purchase_order (id, order_id, name, order_date, arrival_date, status_id)
           VALUES (6, 'PO-2026-006', 'A', '2026-12-10', '2026-12-15', 1);
         INSERT INTO junc_purchase_order_item (purchase_order_id, item_id, quantity)
           VALUES (6, 1, 5);",
      )
      .unwrap();
    let pad = row(&reorder_rows(&connection, TODAY).unwrap(), Item, 1);
    assert_eq!(
      (pad.shortage, pad.suggested_quantity, pad.covered),
      (3, 3, false)
    );
    connection
      .execute("UPDATE purchase_order SET arrival_date = ?1", (TODAY,))
      .unwrap();
    let pad = row(&reorder_rows(&connection, TODAY).unwrap(), Item, 1);
    assert_eq!((pad.on_order, pad.covered), (5, true));
  }

  /// Schema with service orders and purchase orders for on order tests.
  /// Filter (item 10): stock -4, threshold 4; SO 13 (appointment Dec 18)
  /// took 4, SO 15 (due Dec 22) took 2; SO 16 (En attente) and SO 17 (Fini)
  /// do not count. Plug (item 11): low stock, covered by PO 10. Kit 3 below
  /// zero needs parts of Clamp (item 12).
  fn on_order_database() -> Connection {
    let connection = database();
    connection
      .execute_batch(
        "INSERT INTO item (id, name, quantity, low_stock_at) VALUES
           (10, 'Filter', -4, 4), (11, 'Plug', 3, 4), (12, 'Clamp', 0, NULL);
         INSERT INTO item_box (id, name, quantity, low_stock_at) VALUES (10, 'Plug box', 1, 1);
         INSERT INTO assembly (id, name, quantity) VALUES (3, 'Clamp kit', -1);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (3, 12, 2);
         INSERT INTO service_order (id, date_created, date_due, status_id) VALUES
           (13, '2026-12-01', '2026-12-28', 2),
           (15, '2026-12-01', '2026-12-22', 2),
           (16, '2026-12-01', NULL, 1),
           (17, '2026-12-01', NULL, 3),
           (18, '2026-12-01', NULL, 2);
         INSERT INTO appointment (id, date_taken, date_occurring, time_occurring, service_order_id)
           VALUES (1, '2026-12-01', '2026-12-18', '09:00', 13);
         INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES
           (13, 10, 4), (15, 10, 2), (16, 10, 9), (17, 10, 3);
         INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity) VALUES
           (13, 3, 1), (18, 3, 1);
         INSERT INTO purchase_order (id, order_id, name, order_date, arrival_date, status_id) VALUES
           (6, 'PO-2026-006', 'A', '2026-12-10', '2026-12-16', 1),
           (7, 'PO-2026-007', 'B', '2026-12-10', '2026-12-30', 2),
           (8, 'PO-2026-008', 'C', '2026-12-10', NULL, 1),
           (9, 'PO-2026-009', 'D', '2026-12-01', '2026-12-10', 3),
           (10, 'PO-2026-010', 'E', '2026-12-10', '2027-02-01', 1),
           (11, 'PO-2026-011', 'F', '2026-12-10', NULL, 2);
         INSERT INTO junc_purchase_order_item (purchase_order_id, item_id, quantity) VALUES
           (6, 10, 3), (7, 10, 2), (8, 10, 5), (9, 10, 7), (10, 11, 2);
         INSERT INTO junc_purchase_order_item_box (purchase_order_id, item_box_id, quantity)
           VALUES (11, 10, 4);",
      )
      .unwrap();
    connection
  }

  fn row(rows: &[ReorderRow], kind: ReorderKind, id: i64) -> ReorderRow {
    rows
      .iter()
      .find(|row| row.kind == kind && row.id == id)
      .cloned()
      .unwrap()
  }

  #[test]
  fn needs_come_from_en_cours_orders_with_their_dates() {
    let rows = reorder_rows(&on_order_database(), TODAY).unwrap();
    let filter = row(&rows, Item, 10);
    assert_eq!(
      filter.needs,
      vec![
        need(13, "2026-12-18", 4),
        ReorderNeed {
          service_order_id: 15,
          needed_by: "2026-12-20".into(),
          date_source: NeedDateSource::DueDate,
          quantity: 2,
        },
      ]
    );
  }

  /// SS-266: a service line needs item parts of its version × its quantity,
  /// added to item lines of same order; En attente lines do not count.
  #[test]
  fn service_line_needs_its_item_parts() {
    let connection = on_order_database();
    connection
      .execute_batch(
        "INSERT INTO service (id, name, status_id) VALUES (1, 'Filter job', 2);
         INSERT INTO service (id, name, status_id, price, version_of, version_number)
           VALUES (2, 'Filter job', 4, 50.0, 1, 1);
         INSERT INTO junc_service_item (service_id, item_id, quantity) VALUES (2, 10, 2);
         INSERT INTO junc_service_order_service (service_order_id, service_id, quantity)
           VALUES (15, 2, 2), (16, 2, 5);",
      )
      .unwrap();
    let rows = reorder_rows(&connection, TODAY).unwrap();
    let needs: Vec<(i64, i64)> = row(&rows, Item, 10)
      .needs
      .iter()
      .map(|need| (need.service_order_id, need.quantity))
      .collect();
    assert_eq!(needs, vec![(13, 4), (15, 6)]);
  }

  #[test]
  fn kit_line_needs_parts_of_kits_that_kit_stock_does_not_cover() {
    // Kit stock -1 with 2 kits on orders: 1 kit was in stock for SO 18 (no
    // date: today, earliest), SO 13 needs parts of 1 kit.
    let rows = reorder_rows(&on_order_database(), TODAY).unwrap();
    let clamp = row(&rows, Item, 12);
    assert_eq!(clamp.kit_need, 2);
    assert_eq!(clamp.needs, vec![need(13, "2026-12-18", 2)]);
    assert_eq!(clamp.suggested_quantity, 2);
  }

  #[test]
  fn row_counts_open_orders_that_arrive_in_time() {
    let rows = reorder_rows(&on_order_database(), TODAY).unwrap();
    let filter = row(&rows, Item, 10);
    // Stock 2 - needs 6 + on order 5 = 1, SO 15 misses 1 (PO 7 is late for
    // it) -> suggested 3 (threshold 4).
    let summary: Vec<(i64, Option<&str>, i64, OnOrderStatus)> = filter
      .open_orders
      .iter()
      .map(|o| {
        (
          o.purchase_order_id,
          o.arrival_date.as_deref(),
          o.counted_quantity,
          o.status,
        )
      })
      .collect();
    assert_eq!(
      summary,
      vec![
        (6, Some("2026-12-16"), 3, OnOrderStatus::Counts),
        (7, Some("2026-12-30"), 0, OnOrderStatus::TooLate),
        (8, None, 0, OnOrderStatus::NoDate),
      ]
    );
    assert_eq!(filter.open_orders[0].order_id, "PO-2026-006");
    assert_eq!((filter.on_order, filter.shortage), (5, 1));
    assert_eq!(filter.suggested_quantity, 3);
    assert!(!filter.covered);
  }

  #[test]
  fn covered_rows_stay_in_list_with_flag() {
    let rows = reorder_rows(&on_order_database(), TODAY).unwrap();
    // Plug: 3 + 2 on order = 5, above threshold 4.
    let plug = row(&rows, Item, 11);
    assert_eq!(
      (plug.reason, plug.on_order, plug.covered),
      (LowStock, 2, true)
    );
    // Plug box: its order has no arrival date.
    let plug_box = row(&rows, ItemBox, 10);
    assert_eq!((plug_box.on_order, plug_box.covered), (0, false));
    assert_eq!(plug_box.open_orders[0].status, OnOrderStatus::NoDate);
    assert_eq!(plug.open_orders[0].status, OnOrderStatus::Extra);
    // At threshold with nothing on order is not covered.
    let bolt = row(&rows, Item, 2);
    assert_eq!(
      (bolt.on_order, bolt.covered, bolt.suggested_quantity),
      (0, false, 1)
    );
  }

  #[test]
  fn orders_with_empty_arrival_date_sort_last() {
    let connection = on_order_database();
    connection
      .execute(
        "UPDATE purchase_order SET arrival_date = '' WHERE id = 6",
        (),
      )
      .unwrap();
    let rows = reorder_rows(&connection, TODAY).unwrap();
    let filter = row(&rows, Item, 10);
    let orders: Vec<(i64, Option<&str>)> = filter
      .open_orders
      .iter()
      .map(|o| (o.purchase_order_id, o.arrival_date.as_deref()))
      .collect();
    assert_eq!(orders, [(7, Some("2026-12-30")), (6, None), (8, None)]);
  }

  #[test]
  fn received_order_leaves_on_order() {
    let connection = on_order_database();
    let receipt = serde_json::from_value(serde_json::json!({
      "purchaseOrderId": 7,
      "items": [{ "id": 10, "receivedQuantity": 2 }],
      "itemBoxes": [],
    }))
    .unwrap();
    super::super::complete_purchase_order::receive(&connection, &receipt).unwrap();
    let rows = reorder_rows(&connection, TODAY).unwrap();
    let filter = row(&rows, Item, 10);
    assert_eq!(filter.stock, -2);
    let ids: Vec<i64> = filter
      .open_orders
      .iter()
      .map(|o| o.purchase_order_id)
      .collect();
    assert_eq!(ids, [6, 8]);
    // Stock 4 - needs 6 + on order 3 = 1 -> suggested 3.
    assert_eq!((filter.on_order, filter.suggested_quantity), (3, 3));
  }

  #[test]
  fn on_order_json_shape() {
    let rows = reorder_rows(&on_order_database(), TODAY).unwrap();
    let json = serde_json::to_value(row(&rows, Item, 10)).unwrap();
    assert_eq!(json["needs"][1]["dateSource"], "dueDate");
    assert_eq!(json["needs"][0]["neededBy"], "2026-12-18");
    assert_eq!(json["openOrders"][0]["orderId"], "PO-2026-006");
    assert_eq!(json["openOrders"][0]["countedQuantity"], 3);
    assert_eq!(json["openOrders"][0]["status"], "counts");
    assert_eq!(json["openOrders"][1]["status"], "tooLate");
    assert_eq!(json["openOrders"][2]["status"], "noDate");
    assert_eq!(json["onOrder"], 5);
    assert_eq!(json["shortage"], 1);
    assert_eq!(json["covered"], false);
  }
}
