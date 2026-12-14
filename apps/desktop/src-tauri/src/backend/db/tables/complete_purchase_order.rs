//! Purchase orders together with their lines (the items and item boxes on
//! the order, read from the `junc_purchase_order_item` and
//! `junc_purchase_order_item_box` junction tables).

use super::crud_tables::{Item, ItemBox, read_only::PurchaseOrder};
use rusqlite::{Connection, Error, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// Status ids of `po_status`.
pub(crate) const STATUS_IN_TRANSIT: i64 = 2;
pub(crate) const STATUS_FINISHED: i64 = 3;

/// One item on a purchase order: ordered quantity, cost of one unit, and
/// quantity counted at receipt (empty until receipt).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PurchaseOrderItemLine {
  item: Item,
  quantity: i64,
  cost: Option<f64>,
  received_quantity: Option<i64>,
}

/// One item box on a purchase order: ordered quantity, cost of one box, and
/// quantity counted at receipt (empty until receipt).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PurchaseOrderItemBoxLine {
  item_box: ItemBox,
  quantity: i64,
  cost: Option<f64>,
  received_quantity: Option<i64>,
}

/// A purchase order with all of its item and item box lines.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompletePurchaseOrder {
  purchase_order: PurchaseOrder,
  items: Vec<PurchaseOrderItemLine>,
  item_boxes: Vec<PurchaseOrderItemBoxLine>,
}

/// A line to write to a purchase order. `id` is the id of the item or of the
/// item box, depending on the list that contains the line.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PurchaseOrderLineInput {
  id: i64,
  quantity: i64,
  /// Cost of one unit; empty is valid.
  cost: Option<f64>,
}

/// A purchase order and its complete list of lines, sent by the frontend to
/// create or update an order. The lines replace all existing lines.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompletePurchaseOrderInput {
  purchase_order: PurchaseOrder,
  items: Vec<PurchaseOrderLineInput>,
  item_boxes: Vec<PurchaseOrderLineInput>,
}

/// A counted line of a receipt. `id` is id of an item or of a box, as in
/// [`PurchaseOrderLineInput`].
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReceivedLineInput {
  id: i64,
  received_quantity: i64,
}

/// Receipt of an In Transit order: each of its lines exactly once.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReceiptInput {
  purchase_order_id: i64,
  items: Vec<ReceivedLineInput>,
  item_boxes: Vec<ReceivedLineInput>,
}

/// Reads all purchase orders with their lines.
#[tauri::command]
pub(crate) fn read_complete_purchase_order() -> Result<Vec<CompletePurchaseOrder>, String> {
  err_wrap(|| {
    let connection = open()?;
    let mut statement = connection.prepare(&format!("SELECT * FROM {}", PurchaseOrder::TABLE))?;
    let orders = statement
      .query_map([], PurchaseOrder::from_row)?
      .collect::<Result<Vec<_>, _>>()?;

    orders
      .into_iter()
      .map(|order| with_lines(&connection, order))
      .collect()
  })
}

/// Reads one purchase order with its lines. Returns `None` if no purchase
/// order has this id.
#[tauri::command]
pub(crate) fn read_one_complete_purchase_order(
  id: i64,
) -> Result<Option<CompletePurchaseOrder>, String> {
  err_wrap(|| {
    let connection = open()?;
    let order = connection
      .query_row(
        &format!("SELECT * FROM {} WHERE id = ?1", PurchaseOrder::TABLE),
        (id,),
        PurchaseOrder::from_row,
      )
      .optional()?;

    order
      .map(|order| with_lines(&connection, order))
      .transpose()
  })
}

/// Creates a purchase order and its lines in one transaction. The `id` of the
/// purchase order is ignored. Returns the id of the new purchase order.
/// Refused with status Finished: only `receive_purchase_order` sets it.
#[tauri::command]
pub(crate) fn create_complete_purchase_order(
  order: CompletePurchaseOrderInput,
) -> Result<i64, String> {
  validate_lines(&order)?;
  refuse_finished(&order)?;
  err_wrap(|| {
    let mut connection = open()?;
    let transaction = connection.transaction()?;

    let id = order.purchase_order.insert(&transaction)?;
    insert_lines(&transaction, id, &order)?;

    transaction.commit()?;
    Ok(id)
  })
}

/// Updates a purchase order and replaces all of its lines in one transaction.
/// Refused with status Finished, and for an order that is Finished: receipt
/// changed stock, so a Finished order stays as it is.
#[tauri::command]
pub(crate) fn update_complete_purchase_order(
  order: CompletePurchaseOrderInput,
) -> Result<(), String> {
  validate_lines(&order)?;
  refuse_finished(&order)?;
  let mut connection = err_wrap(open)?;
  let transaction = err_wrap(|| connection.transaction())?;
  update(&transaction, &order)?;
  err_wrap(|| transaction.commit())
}

fn update(connection: &Connection, order: &CompletePurchaseOrderInput) -> Result<(), String> {
  let id = order.purchase_order.id;
  match saved_status(connection, id)? {
    None => return Err(format!("Purchase order {id} not found")),
    Some(STATUS_FINISHED) => {
      return Err(format!("Purchase order {id} is finished and cannot change"));
    }
    Some(_) => {}
  }
  err_wrap(|| {
    order.purchase_order.update(connection)?;
    connection.execute(
      "DELETE FROM junc_purchase_order_item WHERE purchase_order_id = ?1",
      (id,),
    )?;
    connection.execute(
      "DELETE FROM junc_purchase_order_item_box WHERE purchase_order_id = ?1",
      (id,),
    )?;
    insert_lines(connection, id, order)
  })
}

/// Status of purchase order `id`; `None` if no order has this id.
fn saved_status(connection: &Connection, id: i64) -> Result<Option<i64>, String> {
  err_wrap(|| {
    connection
      .query_row(
        "SELECT status_id FROM purchase_order WHERE id = ?1",
        (id,),
        |row| row.get(0),
      )
      .optional()
  })
}

/// Receives an In Transit order in one transaction: writes each received
/// quantity on its line, adds it to stock of its item or box (a box line adds
/// boxes, not items in a box), then sets status Finished and `arrival_date`
/// to today. Changes no cost and no vendor link. Refused when order is not In
/// Transit, when order has no lines, when a line of order is missing or comes
/// twice, when a line is not on order, or when a quantity is below 0.
#[tauri::command]
pub(crate) fn receive_purchase_order(receipt: ReceiptInput) -> Result<(), String> {
  let mut connection = err_wrap(open)?;
  let transaction = err_wrap(|| connection.transaction())?;
  receive(&transaction, &receipt)?;
  err_wrap(|| transaction.commit())
}

pub(crate) fn receive(connection: &Connection, receipt: &ReceiptInput) -> Result<(), String> {
  let id = receipt.purchase_order_id;
  match saved_status(connection, id)? {
    None => return Err(format!("Purchase order {id} not found")),
    Some(STATUS_IN_TRANSIT) => {}
    Some(_) => return Err(format!("Purchase order {id} is not In Transit")),
  }

  let item_ids = ordered_ids(connection, id, "item")?;
  let item_box_ids = ordered_ids(connection, id, "item_box")?;
  if item_ids.is_empty() && item_box_ids.is_empty() {
    return Err(format!("Purchase order {id} has no lines to receive"));
  }

  for (table, label, lines, ordered) in [
    ("item", "item", &receipt.items, item_ids),
    ("item_box", "item box", &receipt.item_boxes, item_box_ids),
  ] {
    let mut seen = HashSet::new();
    for line in lines.iter() {
      if line.received_quantity < 0 {
        return Err(format!(
          "The received quantity of {label} {} must be 0 or more",
          line.id
        ));
      }
      if !seen.insert(line.id) {
        return Err(format!(
          "The {label} {} is in the receipt more than once",
          line.id
        ));
      }
      if !ordered.contains(&line.id) {
        return Err(format!("The {label} {} is not on the order", line.id));
      }
    }
    if seen.len() != ordered.len() {
      return Err(format!(
        "Each {label} line of the order needs a received quantity"
      ));
    }

    err_wrap(|| {
      for line in lines.iter() {
        connection.execute(
          &format!(
            "UPDATE junc_purchase_order_{table} SET received_quantity = ?1
             WHERE purchase_order_id = ?2 AND {table}_id = ?3"
          ),
          (line.received_quantity, id, line.id),
        )?;
        connection.execute(
          &format!("UPDATE {table} SET quantity = COALESCE(quantity, 0) + ?1 WHERE id = ?2"),
          (line.received_quantity, line.id),
        )?;
      }
      Ok(())
    })?;
  }

  err_wrap(|| {
    connection.execute(
      "UPDATE purchase_order SET status_id = ?1, arrival_date = date('now', 'localtime')
       WHERE id = ?2",
      (STATUS_FINISHED, id),
    )
  })?;
  Ok(())
}

/// Ids of `table` ("item" or "item_box") on lines of order `id`. Same join
/// as `with_lines`: a line whose item or box no longer exists (old databases
/// without foreign keys) is not on page, so it is not expected either.
fn ordered_ids(connection: &Connection, id: i64, table: &str) -> Result<HashSet<i64>, String> {
  err_wrap(|| {
    let mut statement = connection.prepare(&format!(
      "SELECT line.{table}_id FROM junc_purchase_order_{table} AS line
       JOIN {table} ON {table}.id = line.{table}_id
       WHERE line.purchase_order_id = ?1"
    ))?;
    statement.query_map((id,), |row| row.get(0))?.collect()
  })
}

fn refuse_finished(order: &CompletePurchaseOrderInput) -> Result<(), String> {
  if order.purchase_order.status_id == STATUS_FINISHED {
    return Err("Only a receipt can finish a purchase order".into());
  }
  Ok(())
}

/// Reads the item and item box lines of `order`.
fn with_lines(
  connection: &Connection,
  order: PurchaseOrder,
) -> Result<CompletePurchaseOrder, Error> {
  // Line columns are aliased because `item` and `item_box` also have a
  // `quantity` column (stock) and a `cost` column.
  let mut statement = connection.prepare(
    "SELECT item.*, line.quantity AS line_quantity, line.cost AS line_cost,
            line.received_quantity AS line_received
     FROM junc_purchase_order_item AS line
     JOIN item ON item.id = line.item_id
     WHERE line.purchase_order_id = ?1
     ORDER BY item.name",
  )?;
  let items = statement
    .query_map((order.id,), |row| {
      Ok(PurchaseOrderItemLine {
        item: Item::from_row(row)?,
        quantity: row.get("line_quantity")?,
        cost: row.get("line_cost")?,
        received_quantity: row.get("line_received")?,
      })
    })?
    .collect::<Result<Vec<_>, _>>()?;

  let mut statement = connection.prepare(
    "SELECT item_box.*, line.quantity AS line_quantity, line.cost AS line_cost,
            line.received_quantity AS line_received
     FROM junc_purchase_order_item_box AS line
     JOIN item_box ON item_box.id = line.item_box_id
     WHERE line.purchase_order_id = ?1
     ORDER BY item_box.name",
  )?;
  let item_boxes = statement
    .query_map((order.id,), |row| {
      Ok(PurchaseOrderItemBoxLine {
        item_box: ItemBox::from_row(row)?,
        quantity: row.get("line_quantity")?,
        cost: row.get("line_cost")?,
        received_quantity: row.get("line_received")?,
      })
    })?
    .collect::<Result<Vec<_>, _>>()?;

  Ok(CompletePurchaseOrder {
    purchase_order: order,
    items,
    item_boxes,
  })
}

/// Inserts the lines of `order` for the purchase order `id`.
fn insert_lines(
  connection: &Connection,
  id: i64,
  order: &CompletePurchaseOrderInput,
) -> Result<(), Error> {
  let mut statement = connection.prepare(
    "INSERT INTO junc_purchase_order_item (purchase_order_id, item_id, quantity, cost) VALUES (?1, ?2, ?3, ?4)",
  )?;
  for line in &order.items {
    statement.execute((id, line.id, line.quantity, line.cost))?;
  }

  let mut statement = connection.prepare(
    "INSERT INTO junc_purchase_order_item_box (purchase_order_id, item_box_id, quantity, cost) VALUES (?1, ?2, ?3, ?4)",
  )?;
  for line in &order.item_boxes {
    statement.execute((id, line.id, line.quantity, line.cost))?;
  }
  Ok(())
}

/// Rejects quantities below 1, costs below 0, and an item or item box that
/// occurs twice.
fn validate_lines(order: &CompletePurchaseOrderInput) -> Result<(), String> {
  for (kind, lines) in [("item", &order.items), ("item box", &order.item_boxes)] {
    let mut seen = HashSet::new();
    for line in lines {
      if line.quantity < 1 {
        return Err(format!(
          "The quantity of {kind} {} must be 1 or more",
          line.id
        ));
      }
      if line.cost.is_some_and(|cost| cost < 0.0) {
        return Err(format!("The cost of {kind} {} must be 0 or more", line.id));
      }
      if !seen.insert(line.id) {
        return Err(format!(
          "The {kind} {} is on the order more than once",
          line.id
        ));
      }
    }
  }
  Ok(())
}

/// Opens the database with foreign keys enforced. SQLite turns them off for
/// each new connection, so without this an unknown status, vendor, item or
/// item box id is written without an error.
fn open() -> Result<Connection, Error> {
  let connection = Connection::open("soteria-db")?;
  connection.pragma_update(None, "foreign_keys", true)?;
  Ok(connection)
}

fn err_wrap<T, F>(cb: F) -> Result<T, String>
where
  F: FnOnce() -> Result<T, Error>,
{
  cb().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rejects_unknown_status() {
    // The test data turns on foreign keys for this connection, like `open`.
    let connection = seeded();
    let mut order = read(&connection, 5).purchase_order;
    order.status_id = 99;
    assert!(order.insert(&connection).is_err());

    order.status_id = 2;
    assert!(order.insert(&connection).is_ok());
  }

  /// An in-memory database with the real schema and test data.
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/data_test.sql"))
      .unwrap();
    connection
  }

  fn read(connection: &Connection, id: i64) -> CompletePurchaseOrder {
    let order = connection
      .query_row(
        "SELECT * FROM purchase_order WHERE id = ?1",
        (id,),
        PurchaseOrder::from_row,
      )
      .unwrap();
    with_lines(connection, order).unwrap()
  }

  /// Check on a copy of a real database (never an original), after its
  /// migration: each purchase order opens with its lines, as on PO page.
  /// `SOTERIA_DB_COPY=<copy> cargo test opens_orders_of_db_copy -- --ignored --nocapture`.
  #[test]
  #[ignore]
  fn opens_orders_of_db_copy() {
    let path = std::env::var("SOTERIA_DB_COPY").expect("SOTERIA_DB_COPY");
    crate::connect_database(std::path::Path::new(&path)).unwrap();
    let connection = Connection::open(&path).unwrap();
    let mut statement = connection
      .prepare("SELECT id FROM purchase_order ORDER BY id")
      .unwrap();
    let ids = statement
      .query_map((), |row| row.get::<_, i64>(0))
      .unwrap()
      .collect::<Result<Vec<_>, _>>()
      .unwrap();
    for id in ids {
      let order = read(&connection, id);
      println!(
        "order {id}: status {}, {} item lines (qty {}), {} box lines (qty {})",
        order.purchase_order.status_id,
        order.items.len(),
        order.items.iter().map(|line| line.quantity).sum::<i64>(),
        order.item_boxes.len(),
        order
          .item_boxes
          .iter()
          .map(|line| line.quantity)
          .sum::<i64>()
      );
    }
  }

  #[test]
  fn reads_item_and_item_box_lines() {
    let connection = seeded();
    let order = read(&connection, 1);

    let items: Vec<_> = order
      .items
      .iter()
      .map(|l| (l.item.id, l.quantity))
      .collect();
    let boxes: Vec<_> = order
      .item_boxes
      .iter()
      .map(|l| (l.item_box.id, l.quantity))
      .collect();
    // Sorted by name: "Ceramic Brake Pad Set" before "Front Brake Rotor".
    assert_eq!(items, vec![(1, 12), (6, 4)]);
    assert_eq!(boxes, vec![(1, 2)]);
  }

  #[test]
  fn update_replaces_lines() {
    let mut connection = seeded();
    let current = read(&connection, 5);
    let input = CompletePurchaseOrderInput {
      purchase_order: current.purchase_order,
      items: vec![PurchaseOrderLineInput {
        id: 10,
        quantity: 7,
        cost: Some(3.5),
      }],
      item_boxes: vec![],
    };

    let transaction = connection.transaction().unwrap();
    update(&transaction, &input).unwrap();
    transaction.commit().unwrap();

    let order = read(&connection, 5);
    assert_eq!(order.items.len(), 1);
    assert_eq!((order.items[0].item.id, order.items[0].quantity), (10, 7));
    assert_eq!(
      (order.items[0].cost, order.items[0].received_quantity),
      (Some(3.5), None)
    );
    assert!(order.item_boxes.is_empty());
  }

  #[test]
  fn rejects_bad_lines() {
    let line = |id, quantity| PurchaseOrderLineInput {
      id,
      quantity,
      cost: None,
    };
    let input = |items| CompletePurchaseOrderInput {
      purchase_order: PurchaseOrder::default(),
      items,
      item_boxes: vec![],
    };
    assert!(validate_lines(&input(vec![line(1, 0)])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1), line(1, 2)])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1), line(2, 2)])).is_ok());
    let costed = |cost| PurchaseOrderLineInput {
      id: 1,
      quantity: 1,
      cost: Some(cost),
    };
    assert!(validate_lines(&input(vec![costed(-0.01)])).is_err());
    assert!(validate_lines(&input(vec![costed(0.0)])).is_ok());
  }

  #[test]
  fn refuses_finished_status() {
    let connection = seeded();
    // Order 5 is Pending.
    let mut input = CompletePurchaseOrderInput {
      purchase_order: read(&connection, 5).purchase_order,
      items: vec![],
      item_boxes: vec![],
    };
    input.purchase_order.status_id = STATUS_FINISHED;
    assert!(refuse_finished(&input).is_err());
    input.purchase_order.status_id = 2;
    assert!(refuse_finished(&input).is_ok());
    update(&connection, &input).unwrap();
    assert_eq!(read(&connection, 5).purchase_order.status_id, 2);
  }

  #[test]
  fn refuses_update_of_finished_order() {
    let connection = seeded();
    // Order 1 is Finished, with 2 item lines.
    let mut order = read(&connection, 1).purchase_order;
    order.status_id = 1;
    let mut input = CompletePurchaseOrderInput {
      purchase_order: order,
      items: vec![],
      item_boxes: vec![],
    };
    assert!(update(&connection, &input).is_err());
    let after = read(&connection, 1);
    assert_eq!(after.purchase_order.status_id, STATUS_FINISHED);
    assert_eq!(after.items.len(), 2);

    input.purchase_order.id = 99;
    assert!(update(&connection, &input).is_err());
  }

  fn value<T: rusqlite::types::FromSql>(connection: &Connection, query: &str) -> T {
    connection.query_row(query, (), |row| row.get(0)).unwrap()
  }

  fn counted(id: i64, received_quantity: i64) -> ReceivedLineInput {
    ReceivedLineInput {
      id,
      received_quantity,
    }
  }

  /// Order 4 (In Transit): items 4 and 9 (6 each), box 4 (2).
  fn receipt(items: Vec<ReceivedLineInput>, item_boxes: Vec<ReceivedLineInput>) -> ReceiptInput {
    ReceiptInput {
      purchase_order_id: 4,
      items,
      item_boxes,
    }
  }

  /// Runs `receive` in a transaction kept only on success, as its command.
  fn run(connection: &Connection, receipt: &ReceiptInput) -> Result<(), String> {
    let transaction = connection.unchecked_transaction().unwrap();
    let result = receive(&transaction, receipt);
    if result.is_ok() {
      transaction.commit().unwrap();
    }
    result
  }

  /// Stock of items 4 and 9, box 4; costs of item 4 and box 4 and of their
  /// vendor links; number of links.
  type Snapshot = (
    Option<i64>,
    Option<i64>,
    Option<i64>,
    f64,
    f64,
    f64,
    f64,
    i64,
  );

  fn snapshot(connection: &Connection) -> Snapshot {
    (
      value(connection, "SELECT quantity FROM item WHERE id = 4"),
      value(connection, "SELECT quantity FROM item WHERE id = 9"),
      value(connection, "SELECT quantity FROM item_box WHERE id = 4"),
      value(connection, "SELECT cost FROM item WHERE id = 4"),
      value(connection, "SELECT cost FROM item_box WHERE id = 4"),
      value(
        connection,
        "SELECT cost FROM junc_item_vendor WHERE item_id = 4",
      ),
      value(
        connection,
        "SELECT cost FROM junc_item_box_vendor WHERE item_box_id = 4",
      ),
      value(
        connection,
        "SELECT (SELECT COUNT(*) FROM junc_item_vendor) + (SELECT COUNT(*) FROM junc_item_box_vendor)",
      ),
    )
  }

  #[test]
  fn receipt_adds_stock_and_finishes_order() {
    let connection = seeded();
    // Empty stock counts as 0.
    connection
      .execute("UPDATE item SET quantity = NULL WHERE id = 9", ())
      .unwrap();
    let before = snapshot(&connection);

    run(
      &connection,
      &receipt(vec![counted(9, 7), counted(4, 5)], vec![counted(4, 2)]),
    )
    .unwrap();

    let after = snapshot(&connection);
    assert_eq!(after.0, before.0.map(|stock| stock + 5));
    assert_eq!(after.1, Some(7));
    assert_eq!(after.2, before.2.map(|stock| stock + 2));
    // No cost changes, no new link.
    assert_eq!(
      (after.3, after.4, after.5, after.6, after.7),
      (before.3, before.4, before.5, before.6, before.7)
    );

    let order = read(&connection, 4);
    assert_eq!(order.purchase_order.status_id, STATUS_FINISHED);
    let today: String = value(&connection, "SELECT date('now', 'localtime')");
    let arrival: String = value(
      &connection,
      "SELECT arrival_date FROM purchase_order WHERE id = 4",
    );
    assert_eq!(arrival, today);
    let mut received: Vec<_> = order
      .items
      .iter()
      .map(|line| (line.item.id, line.quantity, line.received_quantity))
      .collect();
    received.sort();
    assert_eq!(received, vec![(4, 6, Some(5)), (9, 6, Some(7))]);
    assert_eq!(order.item_boxes[0].received_quantity, Some(2));

    // Finished: a second receipt is refused and adds nothing.
    assert!(
      run(
        &connection,
        &receipt(vec![counted(9, 7), counted(4, 5)], vec![counted(4, 2)]),
      )
      .is_err()
    );
    assert_eq!(snapshot(&connection), after);
  }

  #[test]
  fn receipt_ignores_line_of_deleted_item() {
    let connection = seeded();
    // An old database without foreign keys can keep a line of a deleted item.
    connection
      .execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM item WHERE id = 9;")
      .unwrap();
    let stock: Option<i64> = value(&connection, "SELECT quantity FROM item WHERE id = 4");

    // Item 9 is not on order any more.
    let with_deleted = receipt(vec![counted(4, 5), counted(9, 6)], vec![counted(4, 2)]);
    assert!(run(&connection, &with_deleted).is_err());

    // Page shows only lines of items that exist, so it sends only those.
    run(
      &connection,
      &receipt(vec![counted(4, 5)], vec![counted(4, 2)]),
    )
    .unwrap();
    let order = read(&connection, 4);
    assert_eq!(order.purchase_order.status_id, STATUS_FINISHED);
    assert_eq!(
      value::<Option<i64>>(&connection, "SELECT quantity FROM item WHERE id = 4"),
      stock.map(|s| s + 5)
    );
  }

  #[test]
  fn refuses_bad_receipts_and_changes_nothing() {
    let connection = seeded();
    let before = snapshot(&connection);
    let all = || vec![counted(4, 6), counted(9, 6)];
    let refused = [
      // Box line missing.
      receipt(all(), vec![]),
      // Item line 2 times.
      receipt(
        vec![counted(4, 6), counted(9, 6), counted(9, 1)],
        vec![counted(4, 2)],
      ),
      // Line not on order.
      receipt(
        vec![counted(4, 6), counted(9, 6), counted(1, 1)],
        vec![counted(4, 2)],
      ),
      // Negative quantity, after item lines are written: rolled back.
      receipt(all(), vec![counted(4, -1)]),
    ];
    for input in &refused {
      assert!(run(&connection, input).is_err());
    }
    // Pending (5) and Finished (1) orders.
    for id in [5, 1] {
      let input = ReceiptInput {
        purchase_order_id: id,
        items: vec![],
        item_boxes: vec![],
      };
      assert!(run(&connection, &input).is_err());
    }

    // In Transit order with no lines.
    connection
      .execute(
        "INSERT INTO purchase_order (order_id, name, order_date, status_id)
         VALUES ('PO-EMPTY', 'Empty', '2026-12-14', ?1)",
        (STATUS_IN_TRANSIT,),
      )
      .unwrap();
    let empty = ReceiptInput {
      purchase_order_id: connection.last_insert_rowid(),
      items: vec![],
      item_boxes: vec![],
    };
    assert!(run(&connection, &empty).is_err());
    assert_eq!(
      read(&connection, empty.purchase_order_id)
        .purchase_order
        .status_id,
      STATUS_IN_TRANSIT
    );

    assert_eq!(snapshot(&connection), before);
    let order = read(&connection, 4);
    assert_eq!(order.purchase_order.status_id, 2);
    assert!(
      order
        .items
        .iter()
        .all(|line| line.received_quantity.is_none())
    );
  }
}
