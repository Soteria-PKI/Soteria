//! Service orders together with their lines (the items, labour and assemblies
//! on the order, read from the `junc_service_order_item`,
//! `junc_service_order_labour` and `junc_service_order_assembly` junction
//! tables).

use super::crud_tables::{Assembly, Item, Labour, ServiceOrder};
use rusqlite::{Connection, Error, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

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

/// A line to write to a service order. `id` is the id of the item, labour or
/// assembly, depending on the list that contains the line.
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

/// The junction tables, as (table, column of the linked id, kind for errors).
const JUNCTIONS: [(&str, &str, &str); 3] = [
  ("junc_service_order_item", "item_id", "item"),
  ("junc_service_order_labour", "labour_id", "labour"),
  ("junc_service_order_assembly", "assembly_id", "assembly"),
];

impl CompleteServiceOrderInput {
  /// The lines in the same order as [`JUNCTIONS`].
  fn lines(&self) -> [&Vec<ServiceOrderLineInput>; 3] {
    [&self.items, &self.labours, &self.assemblies]
  }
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
    let order = connection
      .query_row(
        &format!("SELECT * FROM {} WHERE id = ?1", ServiceOrder::TABLE),
        (id,),
        ServiceOrder::from_row,
      )
      .optional()?;

    order
      .map(|order| with_lines(&connection, order))
      .transpose()
  })
}

/// Creates a service order and its lines in one transaction. The `id` of the
/// service order is ignored. Returns the id of the new service order.
#[tauri::command]
pub(crate) fn create_complete_service_order(
  order: CompleteServiceOrderInput,
) -> Result<i64, String> {
  validate_lines(&order)?;
  err_wrap(|| {
    let mut connection = open()?;
    let transaction = connection.transaction()?;

    let id = order.service_order.insert(&transaction)?;
    insert_lines(&transaction, id, &order)?;

    transaction.commit()?;
    Ok(id)
  })
}

/// Updates a service order and replaces all of its lines in one transaction.
#[tauri::command]
pub(crate) fn update_complete_service_order(
  order: CompleteServiceOrderInput,
) -> Result<(), String> {
  validate_lines(&order)?;
  err_wrap(|| {
    let mut connection = open()?;
    let transaction = connection.transaction()?;
    let id = order.service_order.id;

    if order.service_order.update(&transaction)? == 0 {
      return Err(Error::QueryReturnedNoRows);
    }
    delete_lines(&transaction, id)?;
    insert_lines(&transaction, id, &order)?;

    transaction.commit()
  })
}

/// Deletes a service order and all of its lines in one transaction. Fails if
/// a sale still refers to the order.
#[tauri::command]
pub(crate) fn delete_complete_service_order(id: i64) -> Result<(), String> {
  err_wrap(|| {
    let mut connection = open()?;
    let transaction = connection.transaction()?;

    delete_lines(&transaction, id)?;
    transaction.execute(
      &format!("DELETE FROM {} WHERE id = ?1", ServiceOrder::TABLE),
      (id,),
    )?;

    transaction.commit()
  })
}

/// Reads the item, labour and assembly lines of `order`.
fn with_lines(
  connection: &Connection,
  order: ServiceOrder,
) -> Result<CompleteServiceOrder, Error> {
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
  for ((table, column, _), lines) in JUNCTIONS.iter().zip(order.lines()) {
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
  for (table, _, _) in JUNCTIONS {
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
  for ((_, _, kind), lines) in JUNCTIONS.iter().zip(order.lines()) {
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

/// Opens the database with foreign keys enforced. SQLite turns them off for
/// each new connection, so without this an unknown item, labour, assembly,
/// employee or customer id is written without an error.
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

  /// An in-memory database with the real schema and the service order part
  /// of the test data (the full test data file has unrelated failing inserts).
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(
        "INSERT INTO item (id, name) VALUES (1, 'B item'), (2, 'A item');
         INSERT INTO labour (id, name) VALUES (1, 'Labour');
         INSERT INTO assembly (id, name) VALUES (1, 'Assembly');
         INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01');
         INSERT INTO junc_service_order_item VALUES (1, 1, 2), (1, 2, 1);
         INSERT INTO junc_service_order_labour VALUES (1, 1, 3);",
      )
      .unwrap();
    connection
  }

  fn read(connection: &Connection, id: i64) -> CompleteServiceOrder {
    let order = connection
      .query_row(
        "SELECT * FROM service_order WHERE id = ?1",
        (id,),
        ServiceOrder::from_row,
      )
      .unwrap();
    with_lines(connection, order).unwrap()
  }

  #[test]
  fn reads_all_kinds_of_lines() {
    let connection = seeded();
    let order = read(&connection, 1);

    let items: Vec<_> = order
      .items
      .iter()
      .map(|l| (l.item.id, l.quantity))
      .collect();
    // Sorted by name: "A item" before "B item".
    assert_eq!(items, vec![(2, 1), (1, 2)]);
    assert_eq!(order.labours.len(), 1);
    assert_eq!(order.labours[0].quantity, 3);
    assert!(order.assemblies.is_empty());
  }

  #[test]
  fn replacing_lines_allows_several_of_each_kind() {
    let connection = seeded();
    let line = |id, quantity| ServiceOrderLineInput { id, quantity };
    let input = CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![line(1, 5)],
      labours: vec![],
      assemblies: vec![line(1, 1)],
    };

    delete_lines(&connection, 1).unwrap();
    insert_lines(&connection, 1, &input).unwrap();

    let order = read(&connection, 1);
    assert_eq!(order.items.len(), 1);
    assert_eq!(order.items[0].quantity, 5);
    assert!(order.labours.is_empty());
    assert_eq!(order.assemblies.len(), 1);
  }

  #[test]
  fn rejects_bad_lines() {
    let line = |id, quantity| ServiceOrderLineInput { id, quantity };
    let input = |labours| CompleteServiceOrderInput {
      service_order: ServiceOrder::default(),
      items: vec![],
      labours,
      assemblies: vec![],
    };
    assert!(validate_lines(&input(vec![line(1, 0)])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1), line(1, 2)])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1), line(2, 2)])).is_ok());
  }
}
