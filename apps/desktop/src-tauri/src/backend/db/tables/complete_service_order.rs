//! Service orders together with their lines (the items, labour and assemblies
//! on the order, read from the `junc_service_order_item`,
//! `junc_service_order_labour` and `junc_service_order_assembly` junction
//! tables), their status, and the stock they take.
//!
//! ## Stock
//!
//! While an order is "En cours" or "Fini" it holds stock: the quantity of each
//! item on it, plus the items inside each assembly on it (assembly quantity ×
//! the item's quantity in `junc_assembly_item`), are taken out of
//! `item.quantity`. Labour has no stock. Every change (creating, editing,
//! moving the status, deleting) compares what the order holds before and
//! after, and moves only the difference, so going back to "En attente" puts
//! the stock back and editing an "En cours" order takes or returns the
//! difference. Stock may go below zero; the commands then return a warning for
//! each item that is short, but still save.
//!
//! A "Fini" order is locked: it can't be edited or moved to another status.

use super::crud_tables::{Assembly, Item, Labour, ServiceOrder};
use rusqlite::{Connection, Error, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use ts_rs::TS;

/// Ids of the rows in `so_status` (created by the schema). "En attente" is the
/// default and holds no stock, so only the tests name it.
#[allow(dead_code)]
pub(crate) const STATUS_WAITING: i64 = 1;
pub(crate) const STATUS_IN_PROGRESS: i64 = 2;
pub(crate) const STATUS_FINISHED: i64 = 3;
/// "Archivé" (SS-248): holds no stock, hidden from list. Only tests name it.
#[allow(dead_code)]
pub(crate) const STATUS_ARCHIVED: i64 = 4;

/// Whether an order with this status has its stock taken.
fn holds_stock(status_id: i64) -> bool {
  status_id == STATUS_IN_PROGRESS || status_id == STATUS_FINISHED
}

/// Number of "En cours" orders with a line of assembly `assembly_id`. Their
/// held stock comes from current lines of that assembly, so a change of those
/// lines gives back or takes wrong quantities later. A "Fini" order never
/// moves its stock again, so it does not count.
pub(crate) fn orders_holding_assembly(
  connection: &Connection,
  assembly_id: i64,
) -> Result<i64, Error> {
  connection.query_row(
    &format!(
      "SELECT COUNT(DISTINCT line.service_order_id)
       FROM junc_service_order_assembly AS line
       JOIN {} AS service_order ON service_order.id = line.service_order_id
       WHERE line.assembly_id = ?1 AND service_order.status_id = ?2",
      ServiceOrder::TABLE
    ),
    (assembly_id, STATUS_IN_PROGRESS),
    |row| row.get(0),
  )
}

/// One item on a service order and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderItemLine {
  item: Item,
  quantity: i64,
}

/// One labour on a service order and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderLabourLine {
  labour: Labour,
  quantity: i64,
}

/// One assembly on a service order and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderAssemblyLine {
  assembly: Assembly,
  quantity: i64,
}

/// A service order with all of its item, labour and assembly lines.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteServiceOrder {
  service_order: ServiceOrder,
  items: Vec<ServiceOrderItemLine>,
  labours: Vec<ServiceOrderLabourLine>,
  assemblies: Vec<ServiceOrderAssemblyLine>,
}

/// An item, labour or assembly line to write to a service order. `id` is the
/// id of the item, labour or assembly, depending on the list that contains the
/// line.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderLineInput {
  id: i64,
  quantity: i64,
}

/// A service order and its complete list of lines, sent by the frontend to
/// create or update an order. The lines replace all existing lines.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteServiceOrderInput {
  service_order: ServiceOrder,
  items: Vec<ServiceOrderLineInput>,
  labours: Vec<ServiceOrderLineInput>,
  assemblies: Vec<ServiceOrderLineInput>,
}

/// Result of a change: the order's id and one message per item whose stock
/// went below zero because of it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderSaveResult {
  id: i64,
  warnings: Vec<String>,
}

/// Reads all service orders with their lines.
#[tauri::command]
pub(crate) fn read_complete_service_order() -> Result<Vec<CompleteServiceOrder>, String> {
  err_wrap(|| {
    let connection = open()?;
    let mut statement = connection.prepare(&format!("SELECT * FROM {}", ServiceOrder::TABLE))?;
    let orders = statement
      .query_map([], ServiceOrder::from_row)?
      .collect::<Result<Vec<_>, _>>()?;

    orders
      .into_iter()
      .map(|order| with_lines(&connection, order))
      .collect()
  })
}

/// Reads one service order with its lines. Returns `None` if no service order
/// has this id.
#[tauri::command]
pub(crate) fn read_one_complete_service_order(
  id: i64,
) -> Result<Option<CompleteServiceOrder>, String> {
  err_wrap(|| {
    let connection = open()?;
    read_order(&connection, id)?
      .map(|order| with_lines(&connection, order))
      .transpose()
  })
}

/// Creates a service order and its lines in one transaction, taking stock if
/// its status holds stock. The `id` of the service order is ignored.
#[tauri::command]
pub(crate) fn create_complete_service_order(
  order: CompleteServiceOrderInput,
) -> Result<ServiceOrderSaveResult, String> {
  validate_lines(&order)?;
  run(|transaction| {
    let id = order.service_order.insert(transaction)?;
    insert_lines(transaction, id, &order)?;
    let warnings = move_stock(transaction, &Stock::new(), &held_stock(transaction, id)?)?;
    Ok(ServiceOrderSaveResult { id, warnings })
  })
}

/// Updates a service order and replaces all of its lines in one transaction,
/// moving stock by the difference. Refused for a "Fini" order.
#[tauri::command]
pub(crate) fn update_complete_service_order(
  order: CompleteServiceOrderInput,
) -> Result<ServiceOrderSaveResult, String> {
  validate_lines(&order)?;
  run(|transaction| {
    let id = order.service_order.id;
    ensure_not_finished(transaction, id)?;
    let before = held_stock(transaction, id)?;

    order.service_order.update(transaction)?;
    delete_lines(transaction, id)?;
    insert_lines(transaction, id, &order)?;

    let warnings = move_stock(transaction, &before, &held_stock(transaction, id)?)?;
    Ok(ServiceOrderSaveResult { id, warnings })
  })
}

/// Moves a service order to another status, taking or returning its stock.
/// Refused for a "Fini" order.
#[tauri::command]
pub(crate) fn set_service_order_status(
  id: i64,
  status_id: i64,
) -> Result<ServiceOrderSaveResult, String> {
  run(|transaction| {
    let warnings = change_status(transaction, id, status_id)?;
    Ok(ServiceOrderSaveResult { id, warnings })
  })
}

/// Deletes a service order and all of its lines in one transaction. An
/// "En cours" order gives its stock back; a "Fini" order's stock stays used.
/// Fails if a sale still refers to the order.
#[tauri::command]
pub(crate) fn delete_complete_service_order(id: i64) -> Result<(), String> {
  run(|transaction| {
    let order = read_order(transaction, id)?.ok_or(Error::QueryReturnedNoRows)?;
    if order.status_id != STATUS_FINISHED {
      move_stock(transaction, &held_stock(transaction, id)?, &Stock::new())?;
    }
    delete_lines(transaction, id)?;
    transaction.execute(
      &format!("DELETE FROM {} WHERE id = ?1", ServiceOrder::TABLE),
      (id,),
    )?;
    Ok(())
  })
}

// ---- Stock ------------------------------------------------------------------

/// Quantity of each item (by id) an order holds.
type Stock = BTreeMap<i64, i64>;

/// What order `id` holds right now: nothing unless its status holds stock.
fn held_stock(connection: &Connection, id: i64) -> Result<Stock, Error> {
  let mut stock = Stock::new();
  match read_order(connection, id)? {
    Some(order) if holds_stock(order.status_id) => {}
    _ => return Ok(stock),
  }

  // Items on the order, then the items inside its assemblies. A part with no
  // quantity in `junc_assembly_item` counts once.
  let mut statement = connection.prepare(
    "SELECT item_id, quantity FROM junc_service_order_item WHERE service_order_id = ?1
     UNION ALL
     SELECT part.item_id, line.quantity * COALESCE(part.quantity, 1)
     FROM junc_service_order_assembly AS line
     JOIN junc_assembly_item AS part ON part.assembly_id = line.assembly_id
     WHERE line.service_order_id = ?1",
  )?;
  let rows = statement.query_map((id,), |row| Ok((row.get(0)?, row.get(1)?)))?;
  for row in rows {
    let (item_id, quantity): (i64, i64) = row?;
    *stock.entry(item_id).or_default() += quantity;
  }
  Ok(stock)
}

/// Gives back what the order held `before` and takes what it holds `after`,
/// changing each item's stock only by the difference. Returns a warning for
/// each item that this change left below zero.
fn move_stock(
  connection: &Connection,
  before: &Stock,
  after: &Stock,
) -> Result<Vec<String>, Error> {
  let mut warnings = Vec::new();
  let ids: std::collections::BTreeSet<i64> = before.keys().chain(after.keys()).copied().collect();

  for item_id in ids {
    let taken =
      after.get(&item_id).copied().unwrap_or(0) - before.get(&item_id).copied().unwrap_or(0);
    if taken == 0 {
      continue;
    }
    // A missing stock quantity counts as 0.
    connection.execute(
      "UPDATE item SET quantity = COALESCE(quantity, 0) - ?1 WHERE id = ?2",
      (taken, item_id),
    )?;
    let (name, left): (String, i64) = connection.query_row(
      "SELECT name, quantity FROM item WHERE id = ?1",
      (item_id,),
      |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if taken > 0 && left < 0 {
      warnings.push(format!("{name}: {left} in stock"));
    }
  }
  Ok(warnings)
}

/// Moves order `id` to `status_id`, taking or returning its stock. Refused for
/// a "Fini" order.
fn change_status(connection: &Connection, id: i64, status_id: i64) -> Result<Vec<String>, Error> {
  ensure_not_finished(connection, id)?;
  let before = held_stock(connection, id)?;
  connection.execute(
    &format!(
      "UPDATE {} SET status_id = ?1 WHERE id = ?2",
      ServiceOrder::TABLE
    ),
    (status_id, id),
  )?;
  move_stock(connection, &before, &held_stock(connection, id)?)
}

// ---- Reading and writing ----------------------------------------------------

fn read_order(connection: &Connection, id: i64) -> Result<Option<ServiceOrder>, Error> {
  connection
    .query_row(
      &format!("SELECT * FROM {} WHERE id = ?1", ServiceOrder::TABLE),
      (id,),
      ServiceOrder::from_row,
    )
    .optional()
}

/// Fails if order `id` doesn't exist or is "Fini" (locked).
fn ensure_not_finished(connection: &Connection, id: i64) -> Result<(), Error> {
  let order = read_order(connection, id)?.ok_or(Error::QueryReturnedNoRows)?;
  if order.status_id == STATUS_FINISHED {
    return Err(Error::ToSqlConversionFailure(
      "This service order is finished (Fini) and can no longer be changed".into(),
    ));
  }
  Ok(())
}

/// Reads the item, labour and assembly lines of `order`.
fn with_lines(connection: &Connection, order: ServiceOrder) -> Result<CompleteServiceOrder, Error> {
  Ok(CompleteServiceOrder {
    items: read_lines(connection, order.id, "item", |row| {
      Ok(ServiceOrderItemLine {
        item: Item::from_row(row)?,
        quantity: row.get("line_quantity")?,
      })
    })?,
    labours: read_lines(connection, order.id, "labour", |row| {
      Ok(ServiceOrderLabourLine {
        labour: Labour::from_row(row)?,
        quantity: row.get("line_quantity")?,
      })
    })?,
    assemblies: read_lines(connection, order.id, "assembly", |row| {
      Ok(ServiceOrderAssemblyLine {
        assembly: Assembly::from_row(row)?,
        quantity: row.get("line_quantity")?,
      })
    })?,
    service_order: order,
  })
}

/// Reads the lines of service order `id` from `junc_service_order_<table>`,
/// joined with `<table>` and sorted by name.
fn read_lines<T>(
  connection: &Connection,
  id: i64,
  table: &str,
  map: impl FnMut(&Row<'_>) -> Result<T, Error>,
) -> Result<Vec<T>, Error> {
  // `line_quantity` is aliased because `item` also has a `quantity` column
  // (the quantity in stock).
  let mut statement = connection.prepare(&format!(
    "SELECT {table}.*, line.quantity AS line_quantity
     FROM junc_service_order_{table} AS line
     JOIN {table} ON {table}.id = line.{table}_id
     WHERE line.service_order_id = ?1
     ORDER BY {table}.name"
  ))?;
  statement
    .query_map((id,), map)?
    .collect::<Result<Vec<_>, _>>()
}

/// Inserts the lines of `order` for the service order `id`.
fn insert_lines(
  connection: &Connection,
  id: i64,
  order: &CompleteServiceOrderInput,
) -> Result<(), Error> {
  for (table, column, lines) in [
    ("junc_service_order_item", "item_id", &order.items),
    ("junc_service_order_labour", "labour_id", &order.labours),
    (
      "junc_service_order_assembly",
      "assembly_id",
      &order.assemblies,
    ),
  ] {
    let mut statement = connection.prepare(&format!(
      "INSERT INTO {table} (service_order_id, {column}, quantity) VALUES (?1, ?2, ?3)"
    ))?;
    for line in lines {
      statement.execute((id, line.id, line.quantity))?;
    }
  }
  Ok(())
}

/// Deletes all lines of the service order `id`.
fn delete_lines(connection: &Connection, id: i64) -> Result<(), Error> {
  for table in [
    "junc_service_order_item",
    "junc_service_order_labour",
    "junc_service_order_assembly",
  ] {
    connection.execute(
      &format!("DELETE FROM {table} WHERE service_order_id = ?1"),
      (id,),
    )?;
  }
  Ok(())
}

/// Rejects quantities below 1 and an item, labour or assembly that occurs
/// twice.
fn validate_lines(order: &CompleteServiceOrderInput) -> Result<(), String> {
  for (kind, lines) in [
    ("item", &order.items),
    ("labour", &order.labours),
    ("assembly", &order.assemblies),
  ] {
    let mut seen = HashSet::new();
    for line in lines {
      if line.quantity < 1 {
        return Err(format!(
          "The quantity of {kind} {} must be 1 or more",
          line.id
        ));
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

/// Runs `body` in a transaction on a connection with foreign keys enforced,
/// committing only if it succeeds.
fn run<T>(body: impl FnOnce(&Connection) -> Result<T, Error>) -> Result<T, String> {
  err_wrap(|| {
    let mut connection = open()?;
    let transaction = connection.transaction()?;
    let result = body(&transaction)?;
    transaction.commit()?;
    Ok(result)
  })
}

/// Opens the database with foreign keys enforced. SQLite turns them off for
/// each new connection, so without this an unknown item, labour, assembly,
/// employee, customer or status id is written without an error.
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

  /// An in-memory database with the real schema and a small set of data (the
  /// full test data file has unrelated failing inserts):
  /// - items 1 "B item" (stock 10) and 2 "A item" (stock 1)
  /// - assembly 1, made of 2 × item 1
  /// - order 1 "En attente" with 2 × item 1, 3 × labour 1 and 1 × assembly 1
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(
        "PRAGMA foreign_keys = ON;
         INSERT INTO item (id, name, quantity) VALUES (1, 'B item', 10), (2, 'A item', 1);
         INSERT INTO labour (id, name) VALUES (1, 'Labour');
         INSERT INTO assembly (id, name) VALUES (1, 'Assembly');
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (1, 1, 2);
         INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01');
         INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES (1, 1, 2);
         INSERT INTO junc_service_order_labour (service_order_id, labour_id, quantity) VALUES (1, 1, 3);
         INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity) VALUES (1, 1, 1);",
      )
      .unwrap();
    connection
  }

  fn read(connection: &Connection, id: i64) -> CompleteServiceOrder {
    with_lines(connection, read_order(connection, id).unwrap().unwrap()).unwrap()
  }

  fn stock(connection: &Connection, item_id: i64) -> i64 {
    connection
      .query_row("SELECT quantity FROM item WHERE id = ?1", (item_id,), |r| {
        r.get(0)
      })
      .unwrap()
  }

  #[test]
  fn reads_all_kinds_of_lines() {
    let connection = seeded();
    let order = read(&connection, 1);
    assert_eq!(order.service_order.status_id, STATUS_WAITING);
    assert_eq!(order.items.len(), 1);
    assert_eq!(order.items[0].quantity, 2);
    assert_eq!(order.labours.len(), 1);
    assert_eq!(order.labours[0].quantity, 3);
    assert_eq!(order.assemblies[0].quantity, 1);
  }

  #[test]
  fn in_progress_takes_items_and_assembly_parts() {
    let connection = seeded();
    // 2 items + 1 assembly × 2 parts = 4 of item 1.
    assert!(
      change_status(&connection, 1, STATUS_IN_PROGRESS)
        .unwrap()
        .is_empty()
    );
    assert_eq!(stock(&connection, 1), 6);

    // Finishing takes nothing more.
    change_status(&connection, 1, STATUS_FINISHED).unwrap();
    assert_eq!(stock(&connection, 1), 6);
  }

  #[test]
  fn going_back_to_waiting_returns_stock() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(stock(&connection, 1), 10);
  }

  #[test]
  fn archiving_returns_stock_and_finished_orders_cannot_be_archived() {
    // Restore goes back to "En attente" (SS-248).
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    change_status(&connection, 1, STATUS_ARCHIVED).unwrap();
    assert_eq!(stock(&connection, 1), 10);
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(stock(&connection, 1), 10);

    change_status(&connection, 1, STATUS_FINISHED).unwrap();
    assert!(change_status(&connection, 1, STATUS_ARCHIVED).is_err());
  }

  #[test]
  fn finished_orders_are_locked() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_FINISHED).unwrap();
    assert!(change_status(&connection, 1, STATUS_IN_PROGRESS).is_err());
    assert!(ensure_not_finished(&connection, 1).is_err());
  }

  #[test]
  fn editing_in_progress_moves_only_the_difference_and_warns_when_short() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    let before = held_stock(&connection, 1).unwrap();

    // Now 1 × item 1 (no assembly) and 3 × item 2, which only has 1 in stock.
    let line = |id, quantity| ServiceOrderLineInput { id, quantity };
    let input = CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![line(1, 1), line(2, 3)],
      labours: vec![],
      assemblies: vec![],
    };
    delete_lines(&connection, 1).unwrap();
    insert_lines(&connection, 1, &input).unwrap();
    let warnings = move_stock(&connection, &before, &held_stock(&connection, 1).unwrap()).unwrap();

    assert_eq!(stock(&connection, 1), 9); // 4 held before, 1 now: 3 returned
    assert_eq!(stock(&connection, 2), -2); // allowed, with a warning
    assert_eq!(warnings, vec!["A item: -2 in stock".to_string()]);
  }

  #[test]
  fn rejects_bad_lines() {
    let line = |id, quantity| ServiceOrderLineInput { id, quantity };
    let input = |items, labours| CompleteServiceOrderInput {
      service_order: ServiceOrder::default(),
      items,
      labours,
      assemblies: vec![],
    };
    assert!(validate_lines(&input(vec![line(1, 0)], vec![])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1), line(1, 2)], vec![])).is_err());
    assert!(validate_lines(&input(vec![], vec![line(1, 1), line(1, 2)])).is_err());
    assert!(validate_lines(&input(vec![], vec![line(1, 0)])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1)], vec![line(1, 2)])).is_ok());
  }
}
