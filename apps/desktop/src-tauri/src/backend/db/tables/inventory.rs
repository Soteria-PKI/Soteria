//! Rules shared by the 4 inventory types: item, box, labour and assembly.
//! Ids repeat across their 4 tables, so a record is a type and an id.

use super::complete_service::{open, sql};
use crate::backend::db::service_migration::STATUS_VERSION;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Type of an inventory record, as in the routes (`/inventory/<type>/<id>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum InventoryType {
  Item,
  #[serde(rename = "box")]
  ItemBox,
  Labour,
  Assembly,
}

impl InventoryType {
  /// Table of this type.
  pub(crate) fn table(self) -> &'static str {
    match self {
      InventoryType::Item => "item",
      InventoryType::ItemBox => "item_box",
      InventoryType::Labour => "labour",
      InventoryType::Assembly => "assembly",
    }
  }
}

/// Count of each kind of reference to one record.
#[derive(Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InventoryUsage {
  /// Services with a line of this record, in their working copy or in a
  /// version. One service counts once.
  services: i64,
  /// Frozen service versions with a line of this record.
  service_versions: i64,
  service_orders: i64,
  purchase_orders: i64,
  /// Boxes that contain this item.
  boxes: i64,
  /// Assemblies with a line of this item.
  assemblies: i64,
  sales: i64,
}

/// Counts what uses record `id` of type `kind`. An unknown id gives 0 counts.
#[tauri::command]
pub(crate) fn read_inventory_usage(kind: InventoryType, id: i64) -> Result<InventoryUsage, String> {
  sql(usage(&open()?, kind, id))
}

pub(crate) fn usage(
  connection: &Connection,
  kind: InventoryType,
  id: i64,
) -> rusqlite::Result<InventoryUsage> {
  let table = kind.table();
  let count = |query: &str| connection.query_row(query, (id,), |row| row.get::<_, i64>(0));
  let mut usage = InventoryUsage::default();

  // Services and service orders have no box lines.
  if kind != InventoryType::ItemBox {
    usage.services = count(&format!(
      "SELECT COUNT(DISTINCT COALESCE(service.version_of, service.id))
       FROM junc_service_{table} AS line JOIN service ON service.id = line.service_id
       WHERE line.{table}_id = ?1"
    ))?;
    usage.service_versions = count(&format!(
      "SELECT COUNT(*)
       FROM junc_service_{table} AS line JOIN service ON service.id = line.service_id
       WHERE line.{table}_id = ?1 AND service.status_id = {STATUS_VERSION}"
    ))?;
    usage.service_orders = count(&format!(
      "SELECT COUNT(DISTINCT service_order_id) FROM junc_service_order_{table}
       WHERE {table}_id = ?1"
    ))?;
  }
  if matches!(kind, InventoryType::Item | InventoryType::ItemBox) {
    usage.purchase_orders = count(&format!(
      "SELECT COUNT(DISTINCT purchase_order_id) FROM junc_purchase_order_{table}
       WHERE {table}_id = ?1"
    ))?;
  }
  if kind == InventoryType::Item {
    usage.boxes = count("SELECT COUNT(*) FROM item_box WHERE contained_item_id = ?1")?;
    usage.assemblies =
      count("SELECT COUNT(DISTINCT assembly_id) FROM junc_assembly_item WHERE item_id = ?1")?;
  }
  usage.sales = count(&format!("SELECT COUNT(*) FROM sale WHERE {table}_id = ?1"))?;
  Ok(usage)
}

#[cfg(test)]
mod tests {
  use super::*;
  use InventoryType::{Assembly, Item, ItemBox, Labour};

  /// Schema with item 1 (used), item 2 (unused), box 1, labour 1, assembly 1.
  fn database() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(
        "INSERT INTO item (id, sku, name) VALUES (1, 'I1', 'Pad'), (2, 'I2', 'Spare');
         INSERT INTO item_box (id, sku, name) VALUES (1, 'B1', 'Pad box');
         INSERT INTO labour (id, sku, name) VALUES (1, 'L1', 'Fit');
         INSERT INTO assembly (id, sku, name) VALUES (1, 'A1', 'Kit');
         INSERT INTO service (id, name, status_id) VALUES (1, 'Brakes', 2), (2, 'Other', 1);
         INSERT INTO service (id, name, status_id, version_of, version_number)
           VALUES (3, 'Brakes', 4, 1, 1);
         INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01'), (2, '2026-01-02');
         INSERT INTO customer (id, date_created, name) VALUES (1, '2026-01-01', 'C');
         INSERT INTO employee (id, employee_number, name, date_created)
           VALUES (1, 'E1', 'E', '2026-01-01');
         INSERT INTO purchase_order (id, order_id, name, order_date, status_id)
           VALUES (1, 'PO-1', 'Order', '2026-01-01', 1);",
      )
      .unwrap();
    connection
  }

  fn run(connection: &Connection, statements: &str) {
    connection.execute_batch(statements).unwrap();
  }

  fn unused(connection: &Connection, kind: InventoryType, id: i64) -> bool {
    usage(connection, kind, id).unwrap() == InventoryUsage::default()
  }

  #[test]
  fn nothing_uses_new_records() {
    let connection = database();
    for kind in [Item, ItemBox, Labour, Assembly] {
      assert_eq!(
        usage(&connection, kind, 1).unwrap(),
        InventoryUsage::default()
      );
    }
  }

  #[test]
  fn counts_service_lines_once_per_service() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO junc_service_item (service_id, item_id) VALUES (1, 1), (3, 1), (2, 1);
       INSERT INTO junc_service_labour (service_id, labour_id) VALUES (3, 1);
       INSERT INTO junc_service_assembly (service_id, assembly_id) VALUES (2, 1);",
    );
    let item = usage(&connection, Item, 1).unwrap();
    assert_eq!((item.services, item.service_versions), (2, 1));
    // A line only in a version still counts as a service.
    let labour = usage(&connection, Labour, 1).unwrap();
    assert_eq!((labour.services, labour.service_versions), (1, 1));
    assert_eq!(usage(&connection, Assembly, 1).unwrap().services, 1);
    assert!(unused(&connection, ItemBox, 1));
  }

  #[test]
  fn counts_service_orders() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO junc_service_order_item (service_order_id, item_id) VALUES (1, 1), (2, 1);
       INSERT INTO junc_service_order_labour (service_order_id, labour_id) VALUES (1, 1);
       INSERT INTO junc_service_order_assembly (service_order_id, assembly_id) VALUES (2, 1);",
    );
    assert_eq!(usage(&connection, Item, 1).unwrap().service_orders, 2);
    assert_eq!(usage(&connection, Labour, 1).unwrap().service_orders, 1);
    assert_eq!(usage(&connection, Assembly, 1).unwrap().service_orders, 1);
    assert!(unused(&connection, ItemBox, 1));
  }

  #[test]
  fn counts_purchase_order_lines() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO junc_purchase_order_item (purchase_order_id, item_id) VALUES (1, 1);
       INSERT INTO junc_purchase_order_item_box (purchase_order_id, item_box_id) VALUES (1, 1);",
    );
    assert_eq!(usage(&connection, Item, 1).unwrap().purchase_orders, 1);
    assert_eq!(usage(&connection, ItemBox, 1).unwrap().purchase_orders, 1);
    assert!(unused(&connection, Labour, 1));
  }

  #[test]
  fn counts_boxes_and_assemblies_that_hold_an_item() {
    let connection = database();
    run(
      &connection,
      "UPDATE item_box SET contained_item_id = 1, contained_quantity = 4 WHERE id = 1;
       INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (1, 1, 2);",
    );
    let item = usage(&connection, Item, 1).unwrap();
    assert_eq!((item.boxes, item.assemblies), (1, 1));
    // The box and the assembly themselves are not used.
    assert!(unused(&connection, ItemBox, 1));
    assert!(unused(&connection, Assembly, 1));
    assert!(unused(&connection, Item, 2));
  }

  #[test]
  fn counts_sales() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO sale (timestamp, customer_id, employee_id, item_id) VALUES ('t', 1, 1, 1);
       INSERT INTO sale (timestamp, customer_id, employee_id, item_box_id) VALUES ('t', 1, 1, 1);
       INSERT INTO sale (timestamp, customer_id, employee_id, labour_id) VALUES ('t', 1, 1, 1);
       INSERT INTO sale (timestamp, customer_id, employee_id, assembly_id) VALUES ('t', 1, 1, 1);",
    );
    for kind in [Item, ItemBox, Labour, Assembly] {
      assert_eq!(usage(&connection, kind, 1).unwrap().sales, 1, "{kind:?}");
    }
    assert!(unused(&connection, Item, 2));
  }
}
