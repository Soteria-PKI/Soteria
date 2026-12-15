//! Assemblies with their item lines (`junc_assembly_item`). Generic commands
//! can only read those lines (f2c7ff2), so this module writes them.
//!
//! `assembly.price` empty = calculated price (sum of current item price ×
//! quantity); a value = manual price. `assembly.cost` = sum of item cost ×
//! quantity, written at each save.
//!
//! Lines cannot change while kits are in stock (SS-258) or while an "En cours"
//! service order holds kits of an assembly: kits were built from current
//! lines, and an unbuild gives back current lines.
//!
//! Build and unbuild move stock between items and kits (`assembly.quantity`).

use super::archive::refuse_archived;
use super::complete_service::{in_transaction, open, sql};
use super::complete_service_order::orders_holding_assembly;
use super::crud_tables::{Assembly, Item};
use super::inventory::{InventoryType, archived_item, check_sku_free};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// One item on an assembly and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssemblyItemLine {
  item: Item,
  quantity: i64,
}

/// An assembly with its lines and values that Rust calculates.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteAssembly {
  assembly: Assembly,
  items: Vec<AssemblyItemLine>,
  /// Sum of current item price × quantity.
  calculated_price: f64,
  /// Manual price, else calculated price. Services use this price.
  effective_price: f64,
  /// Sum of current item cost × quantity. Save writes it to `assembly.cost`.
  calculated_cost: f64,
}

/// A line to write: an item and its quantity.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssemblyLineInput {
  pub(crate) item_id: i64,
  pub(crate) quantity: i64,
}

/// An assembly and its full list of lines, sent to create or update. Lines
/// replace all existing lines. `cost` is ignored: save calculates it.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteAssemblyInput {
  pub(crate) assembly: Assembly,
  pub(crate) items: Vec<AssemblyLineInput>,
}

/// SQL value: calculated price of assembly `alias` (sum of current item price
/// × quantity). An empty item price counts as 0, an empty line quantity as 1.
pub(crate) fn calculated_price_sql(alias: &str) -> String {
  sum_of_items_sql(alias, "price")
}

/// SQL value: price that services use for assembly `alias`, the manual price
/// or else the calculated price.
pub(crate) fn effective_price_sql(alias: &str) -> String {
  format!("COALESCE({alias}.price, {})", calculated_price_sql(alias))
}

/// SQL value: price of row `alias` of `table` (labour, item or assembly):
/// effective price for an assembly, `price` column for the others.
pub(crate) fn price_sql(table: &str, alias: &str) -> String {
  if table == "assembly" {
    effective_price_sql(alias)
  } else {
    format!("{alias}.price")
  }
}

/// SQL value: cost of assembly `alias`, its `cost` column or else sum of
/// current item cost × quantity (SS-266: service order line cost).
pub(crate) fn effective_cost_sql(alias: &str) -> String {
  format!(
    "COALESCE({alias}.cost, {})",
    sum_of_items_sql(alias, "cost")
  )
}

fn sum_of_items_sql(alias: &str, column: &str) -> String {
  format!(
    "(SELECT COALESCE(SUM(COALESCE(part_item.{column}, 0) * COALESCE(part.quantity, 1)), 0)
      FROM junc_assembly_item AS part JOIN item AS part_item ON part_item.id = part.item_id
      WHERE part.assembly_id = {alias}.id)"
  )
}

/// Reads all assemblies with their lines, archived ones too, sorted by name.
#[tauri::command]
pub(crate) fn read_complete_assembly() -> Result<Vec<CompleteAssembly>, String> {
  read_list(&open()?, false)
}

/// Reads assemblies with their lines, sorted by name; without archived ones
/// when `active_only` (SS-264).
pub(crate) fn read_list(
  connection: &Connection,
  active_only: bool,
) -> Result<Vec<CompleteAssembly>, String> {
  let filter = if active_only {
    "WHERE archived = 0"
  } else {
    ""
  };
  let ids: Vec<i64> = sql(
    connection
      .prepare(&format!("SELECT id FROM assembly {filter} ORDER BY name"))
      .and_then(|mut statement| {
        statement
          .query_map([], |row| row.get(0))?
          .collect::<rusqlite::Result<_>>()
      }),
  )?;
  ids
    .into_iter()
    .map(|id| read(connection, id)?.ok_or_else(|| not_found(id)))
    .collect()
}

/// Reads one assembly with its lines. Returns `None` for an unknown id.
#[tauri::command]
pub(crate) fn read_one_complete_assembly(id: i64) -> Result<Option<CompleteAssembly>, String> {
  read(&open()?, id)
}

/// Creates an assembly and its lines. Returns id of new assembly.
#[tauri::command]
pub(crate) fn create_complete_assembly(assembly: CompleteAssemblyInput) -> Result<i64, String> {
  in_transaction(|connection| create(connection, assembly, None))
}

/// Saves an assembly and replaces its lines.
#[tauri::command]
pub(crate) fn update_complete_assembly(assembly: CompleteAssemblyInput) -> Result<(), String> {
  in_transaction(|connection| update(connection, assembly))
}

pub(crate) fn read(connection: &Connection, id: i64) -> Result<Option<CompleteAssembly>, String> {
  let found = sql(
    connection
      .query_row(
        &format!(
          "SELECT assembly.*, {} AS calculated_price, {} AS effective_price,
                  {} AS calculated_cost
           FROM assembly WHERE id = ?1",
          calculated_price_sql("assembly"),
          effective_price_sql("assembly"),
          sum_of_items_sql("assembly", "cost"),
        ),
        (id,),
        |row: &Row<'_>| {
          Ok(CompleteAssembly {
            assembly: Assembly::from_row(row)?,
            items: Vec::new(),
            calculated_price: row.get("calculated_price")?,
            effective_price: row.get("effective_price")?,
            calculated_cost: row.get("calculated_cost")?,
          })
        },
      )
      .optional(),
  )?;
  let mut complete = match found {
    Some(complete) => complete,
    None => return Ok(None),
  };

  // `line_quantity` is aliased: items also have a `quantity` column (stock).
  complete.items = sql(
    connection
      .prepare(
        "SELECT item.*, COALESCE(line.quantity, 1) AS line_quantity
         FROM junc_assembly_item AS line JOIN item ON item.id = line.item_id
         WHERE line.assembly_id = ?1 ORDER BY item.name",
      )
      .and_then(|mut statement| {
        statement
          .query_map((id,), |row| {
            Ok(AssemblyItemLine {
              item: Item::from_row(row)?,
              quantity: row.get("line_quantity")?,
            })
          })?
          .collect()
      }),
  )?;
  Ok(Some(complete))
}

/// Creates an assembly. `except` is a record whose SKU the new assembly can
/// take (the old record of a type change).
pub(crate) fn create(
  connection: &Connection,
  input: CompleteAssemblyInput,
  except: Option<(InventoryType, i64)>,
) -> Result<i64, String> {
  validate(&input)?;
  refuse_new_archived_items(connection, None, &input.items)?;
  check_sku_free(connection, &input.assembly.sku, except)?;
  let mut assembly = input.assembly;
  assembly.sku = assembly.sku.map(|sku| sku.trim().to_string());
  let id = sql(assembly.insert(connection))?;
  write_lines(connection, id, &input.items)?;
  write_cost(connection, id)?;
  Ok(id)
}

fn update(connection: &Connection, input: CompleteAssemblyInput) -> Result<(), String> {
  validate(&input)?;
  let id = input.assembly.id;
  let exists: bool = sql(connection.query_row(
    "SELECT COUNT(*) > 0 FROM assembly WHERE id = ?1",
    (id,),
    |row| row.get(0),
  ))?;
  if !exists {
    return Err(not_found(id));
  }
  refuse_archived(connection, Assembly::TABLE, id)?;
  refuse_new_archived_items(connection, Some(id), &input.items)?;
  check_sku_free(
    connection,
    &input.assembly.sku,
    Some((InventoryType::Assembly, id)),
  )?;
  if lines_change(connection, id, &input.items)? {
    if kit_stock(connection, id)?.1 > 0 {
      return Err(KITS_IN_STOCK.into());
    }
    if sql(orders_holding_assembly(connection, id))? > 0 {
      return Err(LINES_HELD.into());
    }
  }
  let mut assembly = input.assembly;
  assembly.sku = assembly.sku.map(|sku| sku.trim().to_string());
  sql(assembly.update(connection))?;
  sql(connection.execute(
    "DELETE FROM junc_assembly_item WHERE assembly_id = ?1",
    (id,),
  ))?;
  write_lines(connection, id, &input.items)?;
  write_cost(connection, id)
}

/// Error of a line change while a service order holds stock of an assembly.
pub(crate) const LINES_HELD: &str =
  "Finish or return the service orders that use this assembly to change its items.";

/// Error of a line change while kits are in stock (SS-258).
pub(crate) const KITS_IN_STOCK: &str = "Unbuild all kits to change the items.";

/// Whether `lines` differ from stored lines of assembly `id`. Order of lines
/// does not count; a stored line without quantity counts once.
fn lines_change(
  connection: &Connection,
  id: i64,
  lines: &[AssemblyLineInput],
) -> Result<bool, String> {
  let mut stored: Vec<(i64, i64)> = sql(
    connection
      .prepare(
        "SELECT item_id, COALESCE(quantity, 1) FROM junc_assembly_item WHERE assembly_id = ?1",
      )
      .and_then(|mut statement| {
        statement
          .query_map((id,), |row| Ok((row.get(0)?, row.get(1)?)))?
          .collect()
      }),
  )?;
  let mut sent: Vec<(i64, i64)> = lines
    .iter()
    .map(|line| (line.item_id, line.quantity))
    .collect();
  stored.sort();
  sent.sort();
  Ok(stored != sent)
}

/// Rejects an empty name or SKU, a manual price below 0, a line quantity below
/// 1 or above [`MAX_QUANTITY`], and an item that occurs twice. Create, update
/// and a type change into an assembly use it.
fn validate(input: &CompleteAssemblyInput) -> Result<(), String> {
  let assembly = &input.assembly;
  if assembly.name.trim().is_empty() {
    return Err("The assembly needs a name".into());
  }
  if assembly
    .sku
    .as_deref()
    .is_none_or(|sku| sku.trim().is_empty())
  {
    return Err("The assembly needs a SKU".into());
  }
  if assembly.price.is_some_and(|price| price < 0.0) {
    return Err("The manual price must be 0 or more".into());
  }
  let mut seen = HashSet::new();
  for line in &input.items {
    if line.quantity < 1 {
      return Err(format!(
        "The quantity of item {} must be 1 or more",
        line.item_id
      ));
    }
    if line.quantity > MAX_QUANTITY {
      return Err(format!(
        "The quantity of item {} must be {MAX_QUANTITY} or less",
        line.item_id
      ));
    }
    if !seen.insert(line.item_id) {
      return Err(format!(
        "The item {} is on the assembly more than once",
        line.item_id
      ));
    }
  }
  Ok(())
}

/// Refuses a line of an archived item that assembly `id` (`None`: a new
/// assembly) does not have yet (SS-264). Stored lines of archived items stay
/// valid.
fn refuse_new_archived_items(
  connection: &Connection,
  id: Option<i64>,
  lines: &[AssemblyLineInput],
) -> Result<(), String> {
  for line in lines {
    let archived: Option<String> = sql(
      connection
        .query_row(
          "SELECT name FROM item WHERE id = ?1 AND archived = 1 AND NOT EXISTS
             (SELECT 1 FROM junc_assembly_item WHERE assembly_id = ?2 AND item_id = ?1)",
          (line.item_id, id),
          |row| row.get(0),
        )
        .optional(),
    )?;
    if let Some(name) = archived {
      return Err(archived_item(&name));
    }
  }
  Ok(())
}

fn write_lines(
  connection: &Connection,
  id: i64,
  lines: &[AssemblyLineInput],
) -> Result<(), String> {
  for line in lines {
    sql(connection.execute(
      "INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (?1, ?2, ?3)",
      (id, line.item_id, line.quantity),
    ))?;
  }
  Ok(())
}

/// Writes `assembly.cost` from current item costs.
fn write_cost(connection: &Connection, id: i64) -> Result<(), String> {
  sql(connection.execute(
    &format!(
      "UPDATE assembly SET cost = {} WHERE id = ?1",
      sum_of_items_sql("assembly", "cost")
    ),
    (id,),
  ))?;
  Ok(())
}

// ---- Kit stock (SS-258) -----------------------------------------------------

/// Builds `quantity` kits of assembly `id`: takes their items from stock and
/// adds kits to `assembly.quantity`. Refused when an item is short, with one
/// `"<item>: <needed> needed, <stock> in stock"` per short item, and for an
/// archived assembly. Returns new kit stock.
#[tauri::command]
pub(crate) fn build_assembly(id: i64, quantity: i64) -> Result<i64, String> {
  in_transaction(|connection| build(connection, id, quantity))
}

/// Unbuilds `quantity` kits of assembly `id`: takes kits from
/// `assembly.quantity` and gives their items back to stock. Refused above
/// kit stock and for an archived assembly. Returns new kit stock.
#[tauri::command]
pub(crate) fn unbuild_assembly(id: i64, quantity: i64) -> Result<i64, String> {
  in_transaction(|connection| unbuild_active(connection, id, quantity))
}

/// Unbuild of Unbuild button. Archive and delete use [`unbuild`]: an
/// assembly can lose its kits as it is archived.
fn unbuild_active(connection: &Connection, id: i64, quantity: i64) -> Result<i64, String> {
  refuse_archived(connection, Assembly::TABLE, id)?;
  unbuild(connection, id, quantity)
}

/// One item of an assembly recipe, with its stock. Empty line quantity counts
/// as 1, empty stock as 0.
#[derive(Debug)]
pub(crate) struct Part {
  pub(crate) item_id: i64,
  pub(crate) name: String,
  pub(crate) per_kit: i64,
  pub(crate) stock: i64,
}

/// Recipe of assembly `id` with item names and stock, sorted by item name.
pub(crate) fn parts(connection: &Connection, id: i64) -> Result<Vec<Part>, String> {
  sql(
    connection
      .prepare(
        "SELECT item.id, item.name, COALESCE(line.quantity, 1), COALESCE(item.quantity, 0)
         FROM junc_assembly_item AS line JOIN item ON item.id = line.item_id
         WHERE line.assembly_id = ?1 ORDER BY item.name",
      )
      .and_then(|mut statement| {
        statement
          .query_map((id,), |row| {
            Ok(Part {
              item_id: row.get(0)?,
              name: row.get(1)?,
              per_kit: row.get(2)?,
              stock: row.get(3)?,
            })
          })?
          .collect()
      }),
  )
}

/// Parts that are short for `kits` kits, as `(part, needed)`.
pub(crate) fn short_parts(parts: &[Part], kits: i64) -> Result<Vec<(&Part, i64)>, String> {
  let mut short = Vec::new();
  for part in parts {
    let needed = part.per_kit.checked_mul(kits).ok_or(TOO_LARGE)?;
    if part.stock < needed {
      short.push((part, needed));
    }
  }
  Ok(short)
}

/// Name and kit stock of assembly `id`. Empty stock counts as 0.
pub(crate) fn kit_stock(connection: &Connection, id: i64) -> Result<(String, i64), String> {
  sql(
    connection
      .query_row(
        "SELECT name, COALESCE(quantity, 0) FROM assembly WHERE id = ?1",
        (id,),
        |row| Ok((row.get(0)?, row.get(1)?)),
      )
      .optional(),
  )?
  .ok_or_else(|| not_found(id))
}

fn build(connection: &Connection, id: i64, quantity: i64) -> Result<i64, String> {
  check_quantity(quantity)?;
  refuse_archived(connection, Assembly::TABLE, id)?;
  let (_, stock) = kit_stock(connection, id)?;
  let parts = parts(connection, id)?;
  if parts.is_empty() {
    return Err(NO_ITEMS.into());
  }
  let short: Vec<String> = short_parts(&parts, quantity)?
    .into_iter()
    .map(|(part, needed)| format!("{}: {needed} needed, {} in stock", part.name, part.stock))
    .collect();
  if !short.is_empty() {
    return Err(short.join("; "));
  }
  move_kits(connection, id, stock, &parts, quantity)
}

pub(crate) fn unbuild(connection: &Connection, id: i64, quantity: i64) -> Result<i64, String> {
  check_quantity(quantity)?;
  let (name, stock) = kit_stock(connection, id)?;
  if quantity > stock {
    return Err(format!("{name}: {quantity} to unbuild, {stock} in stock"));
  }
  move_kits(connection, id, stock, &parts(connection, id)?, -quantity)
}

/// Error of a build of an assembly without items.
pub(crate) const NO_ITEMS: &str = "Add items to this assembly before you build it.";

/// Largest quantity of one build, unbuild, stock check, service order line or
/// assembly line.
/// Keeps stock math far from i64 limits.
pub(crate) const MAX_QUANTITY: i64 = 1_000_000;

/// Error of stock math whose result does not fit in i64.
pub(crate) const TOO_LARGE: &str = "The stock values are too large to calculate.";

/// Rejects a quantity below 1 or above [`MAX_QUANTITY`].
pub(crate) fn check_quantity(quantity: i64) -> Result<(), String> {
  if quantity < 1 {
    return Err("The quantity must be 1 or more".into());
  }
  if quantity > MAX_QUANTITY {
    return Err(format!("The quantity must be {MAX_QUANTITY} or less"));
  }
  Ok(())
}

/// Adds `kits` kits (below 0: takes them) to kit stock `stock` and moves their
/// items in opposite direction. Returns new kit stock. All new values are
/// calculated before a write, so an overflow writes nothing.
fn move_kits(
  connection: &Connection,
  id: i64,
  stock: i64,
  parts: &[Part],
  kits: i64,
) -> Result<i64, String> {
  let mut item_stock = Vec::new();
  for part in parts {
    let moved = part.per_kit.checked_mul(kits).ok_or(TOO_LARGE)?;
    let left = part.stock.checked_sub(moved).ok_or(TOO_LARGE)?;
    item_stock.push((left, part.item_id));
  }
  let kit_stock = stock.checked_add(kits).ok_or(TOO_LARGE)?;
  for row in item_stock {
    sql(connection.execute("UPDATE item SET quantity = ?1 WHERE id = ?2", row))?;
  }
  sql(connection.execute(
    "UPDATE assembly SET quantity = ?1 WHERE id = ?2",
    (kit_stock, id),
  ))?;
  Ok(kit_stock)
}

fn not_found(id: i64) -> String {
  format!("Assembly {id} not found")
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::tables::inventory::SKU_IN_USE;

  /// Two items: 1 (price 10, cost 4) and 2 (price 2.5, cost 1).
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
        "INSERT INTO item (id, sku, name, cost, price) VALUES
           (1, 'I1', 'Pad', 4.0, 10.0), (2, 'I2', 'Clip', 1.0, 2.5);",
      )
      .unwrap();
    connection
  }

  fn line(item_id: i64, quantity: i64) -> AssemblyLineInput {
    AssemblyLineInput { item_id, quantity }
  }

  fn input(items: Vec<AssemblyLineInput>) -> CompleteAssemblyInput {
    CompleteAssemblyInput {
      assembly: Assembly {
        sku: Some(" ASM-1 ".into()),
        name: "Brake kit".into(),
        low_stock_at: Some(1),
        ..Default::default()
      },
      items,
    }
  }

  fn one(connection: &Connection, id: i64) -> CompleteAssembly {
    read(connection, id).unwrap().unwrap()
  }

  fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.005
  }

  #[test]
  fn creates_with_lines_and_cost() {
    let connection = database();
    let mut kit = input(vec![line(1, 2), line(2, 4)]);
    kit.assembly.quantity = Some(3);
    let id = create(&connection, kit, None).unwrap();

    let kit = one(&connection, id);
    assert_eq!(kit.assembly.sku.as_deref(), Some("ASM-1"));
    assert_eq!(
      (kit.assembly.quantity, kit.assembly.low_stock_at),
      (Some(3), Some(1))
    );
    // Sorted by item name: Clip, Pad.
    let lines: Vec<(i64, i64)> = kit.items.iter().map(|l| (l.item.id, l.quantity)).collect();
    assert_eq!(lines, vec![(2, 4), (1, 2)]);
    // 2 × 4 + 4 × 1 written at save.
    assert!(close(kit.assembly.cost.unwrap(), 12.0));
    assert!(close(kit.calculated_cost, 12.0));
  }

  #[test]
  fn empty_price_gives_calculated_price() {
    let connection = database();
    let id = create(&connection, input(vec![line(1, 2), line(2, 4)]), None).unwrap();
    let kit = one(&connection, id);
    assert_eq!(kit.assembly.price, None);
    // 2 × 10 + 4 × 2.5
    assert!(close(kit.calculated_price, 30.0));
    assert!(close(kit.effective_price, 30.0));

    // Current item prices count.
    connection
      .execute("UPDATE item SET price = 12.0 WHERE id = 1", ())
      .unwrap();
    assert!(close(one(&connection, id).effective_price, 34.0));

    let mut manual = input(vec![line(1, 2)]);
    manual.assembly.id = id;
    manual.assembly.price = Some(25.0);
    update(&connection, manual).unwrap();
    let kit = one(&connection, id);
    assert!(close(kit.effective_price, 25.0));
    assert!(close(kit.calculated_price, 24.0));
  }

  #[test]
  fn update_replaces_lines_and_cost() {
    let connection = database();
    let id = create(&connection, input(vec![line(1, 2), line(2, 4)]), None).unwrap();

    let mut changed = input(vec![line(2, 1)]);
    changed.assembly.id = id;
    changed.assembly.name = "Clip kit".into();
    changed.assembly.cost = Some(999.0); // ignored
    update(&connection, changed).unwrap();

    let kit = one(&connection, id);
    assert_eq!(kit.assembly.name, "Clip kit");
    let lines: Vec<(i64, i64)> = kit.items.iter().map(|l| (l.item.id, l.quantity)).collect();
    assert_eq!(lines, vec![(2, 1)]);
    assert!(close(kit.assembly.cost.unwrap(), 1.0));

    // Cost is written again at next save after an item cost change.
    connection
      .execute("UPDATE item SET cost = 3.0 WHERE id = 2", ())
      .unwrap();
    let mut again = input(vec![line(2, 1)]);
    again.assembly.id = id;
    update(&connection, again).unwrap();
    assert!(close(one(&connection, id).assembly.cost.unwrap(), 3.0));
  }

  #[test]
  fn refuses_line_change_while_an_order_holds_stock() {
    let connection = database();
    let id = create(&connection, input(vec![line(1, 2), line(2, 4)]), None).unwrap();
    connection
      .execute_batch(&format!(
        "INSERT INTO service_order (id, date_created, status_id) VALUES (1, '2026-01-01', 2);
         INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity)
           VALUES (1, {id}, 1);"
      ))
      .unwrap();
    let lines = |id: i64| -> Vec<(i64, i64)> {
      one(&connection, id)
        .items
        .iter()
        .map(|l| (l.item.id, l.quantity))
        .collect()
    };
    let edit = |items: Vec<AssemblyLineInput>| {
      let mut changed = input(items);
      changed.assembly.id = id;
      changed.assembly.name = "Renamed kit".into();
      update(&connection, changed)
    };

    assert_eq!(edit(vec![line(1, 3), line(2, 4)]).unwrap_err(), LINES_HELD);
    assert_eq!(edit(vec![line(1, 2)]).unwrap_err(), LINES_HELD);
    assert_eq!(lines(id), vec![(2, 4), (1, 2)]);
    // Same lines in another order: other fields save.
    edit(vec![line(2, 4), line(1, 2)]).unwrap();
    assert_eq!(one(&connection, id).assembly.name, "Renamed kit");

    // Finished order keeps its stock for good, so lines can change.
    connection
      .execute("UPDATE service_order SET status_id = 3 WHERE id = 1", ())
      .unwrap();
    edit(vec![line(1, 1)]).unwrap();
    assert_eq!(lines(id), vec![(1, 1)]);
  }

  #[test]
  fn refuses_line_change_while_kits_are_in_stock() {
    let connection = database();
    let mut kit = input(vec![line(1, 2)]);
    kit.assembly.quantity = Some(2);
    let id = create(&connection, kit, None).unwrap();
    let edit = |items: Vec<AssemblyLineInput>, kits: Option<i64>| {
      let mut changed = input(items);
      changed.assembly.id = id;
      changed.assembly.name = "Renamed kit".into();
      changed.assembly.quantity = kits;
      update(&connection, changed)
    };

    // Stored stock counts, not stock of same save.
    assert_eq!(edit(vec![line(1, 3)], Some(2)).unwrap_err(), KITS_IN_STOCK);
    assert_eq!(edit(vec![line(1, 3)], Some(0)).unwrap_err(), KITS_IN_STOCK);
    assert_eq!(one(&connection, id).items[0].quantity, 2);
    // Same lines: other fields save.
    edit(vec![line(1, 2)], Some(2)).unwrap();
    assert_eq!(one(&connection, id).assembly.name, "Renamed kit");

    unbuild(&connection, id, 2).unwrap();
    edit(vec![line(1, 3)], Some(0)).unwrap();
    assert_eq!(one(&connection, id).items[0].quantity, 3);
  }

  #[test]
  fn refuses_bad_input() {
    let connection = database();
    let refused = |edit: fn(&mut CompleteAssemblyInput)| {
      let mut bad = input(vec![line(1, 1)]);
      edit(&mut bad);
      create(&connection, bad, None).is_err()
    };
    assert!(refused(|bad| bad.assembly.name = " ".into()));
    assert!(refused(|bad| bad.assembly.sku = None));
    assert!(refused(|bad| bad.assembly.sku = Some("  ".into())));
    assert!(refused(|bad| bad.assembly.price = Some(-0.01)));
    assert!(refused(|bad| bad.items[0].quantity = 0));
    assert!(refused(|bad| bad.items.push(line(1, 3))));
    let count: i64 = connection
      .query_row("SELECT COUNT(*) FROM assembly", (), |row| row.get(0))
      .unwrap();
    assert_eq!(count, 0);
    // Unknown item (foreign key). Command rolls back its transaction.
    assert!(refused(|bad| bad.items.push(line(9, 1))));

    // Manual price 0 is fine.
    let mut free = input(vec![]);
    free.assembly.price = Some(0.0);
    free.assembly.sku = Some("ASM-2".into());
    assert!(create(&connection, free, None).is_ok());

    // Unknown assembly.
    let mut missing = input(vec![]);
    missing.assembly.id = 42;
    assert!(update(&connection, missing).is_err());
  }

  #[test]
  fn refuses_line_quantity_above_max() {
    let connection = database();
    let error = format!("The quantity of item 1 must be {MAX_QUANTITY} or less");
    assert_eq!(
      create(&connection, input(vec![line(1, MAX_QUANTITY + 1)]), None).unwrap_err(),
      error
    );
    let id = create(&connection, input(vec![line(1, MAX_QUANTITY)]), None).unwrap();
    let mut too_many = input(vec![line(1, MAX_QUANTITY + 1)]);
    too_many.assembly.id = id;
    assert_eq!(update(&connection, too_many).unwrap_err(), error);
    assert_eq!(one(&connection, id).items[0].quantity, MAX_QUANTITY);
  }

  #[test]
  fn refuses_sku_of_another_record() {
    let connection = database();
    let mut taken = input(vec![]);
    taken.assembly.sku = Some(" i1".into());
    assert_eq!(create(&connection, taken, None).unwrap_err(), SKU_IN_USE);

    let id = create(&connection, input(vec![]), None).unwrap();
    let mut same = input(vec![]);
    same.assembly.id = id;
    assert!(update(&connection, same).is_ok());
    let mut other = input(vec![]);
    other.assembly.id = id;
    other.assembly.sku = Some("I2".into());
    assert_eq!(update(&connection, other).unwrap_err(), SKU_IN_USE);

    // An old duplicate of an unchanged SKU does not block a save.
    connection
      .execute(
        "INSERT INTO item (id, sku, name) VALUES (3, 'asm-1', 'Copy')",
        (),
      )
      .unwrap();
    let mut renamed = input(vec![]);
    renamed.assembly.id = id;
    renamed.assembly.name = "Renamed kit".into();
    assert!(update(&connection, renamed).is_ok());
  }

  /// Shared SQL gives the same price as a read.
  #[test]
  fn effective_price_sql_matches_read() {
    let connection = database();
    let id = create(&connection, input(vec![line(1, 1), line(2, 2)]), None).unwrap();
    let price: f64 = connection
      .query_row(
        &format!(
          "SELECT {} FROM assembly AS kit WHERE kit.id = ?1",
          effective_price_sql("kit")
        ),
        (id,),
        |row| row.get(0),
      )
      .unwrap();
    assert!(close(price, one(&connection, id).effective_price));
    assert!(close(price, 15.0));
  }

  // ---- Build and unbuild (SS-258) ----

  /// "Brake kit" of 2 × Pad and 1 × Clip, with given kit, Pad and Clip stock.
  fn kit(connection: &Connection, kits: Option<i64>, pad: Option<i64>, clip: Option<i64>) -> i64 {
    let mut kit = input(vec![line(1, 2), line(2, 1)]);
    kit.assembly.quantity = kits;
    let id = create(connection, kit, None).unwrap();
    for (item_id, stock) in [(1, pad), (2, clip)] {
      connection
        .execute(
          "UPDATE item SET quantity = ?1 WHERE id = ?2",
          (stock, item_id),
        )
        .unwrap();
    }
    id
  }

  /// Kit, Pad and Clip stock.
  fn stocks(connection: &Connection, id: i64) -> (Option<i64>, Option<i64>, Option<i64>) {
    let read = |sql: &str, id: i64| connection.query_row(sql, (id,), |row| row.get(0)).unwrap();
    let item = "SELECT quantity FROM item WHERE id = ?1";
    (
      read("SELECT quantity FROM assembly WHERE id = ?1", id),
      read(item, 1),
      read(item, 2),
    )
  }

  #[test]
  fn build_takes_items_and_adds_kits() {
    let connection = database();
    let id = kit(&connection, Some(3), Some(10), Some(5));
    assert_eq!(build(&connection, id, 2), Ok(5));
    assert_eq!(stocks(&connection, id), (Some(5), Some(6), Some(3)));
  }

  #[test]
  fn short_item_stops_build_and_moves_nothing() {
    let connection = database();
    let id = kit(&connection, Some(3), Some(3), Some(5));
    assert_eq!(
      build(&connection, id, 2).unwrap_err(),
      "Pad: 4 needed, 3 in stock"
    );
    assert_eq!(stocks(&connection, id), (Some(3), Some(3), Some(5)));

    connection
      .execute("UPDATE item SET quantity = 1 WHERE id = 2", ())
      .unwrap();
    assert_eq!(
      build(&connection, id, 2).unwrap_err(),
      "Clip: 2 needed, 1 in stock; Pad: 4 needed, 3 in stock"
    );
    assert_eq!(stocks(&connection, id), (Some(3), Some(3), Some(1)));
  }

  #[test]
  fn empty_part_quantity_counts_1_and_empty_stock_counts_0() {
    let connection = database();
    let id = kit(&connection, None, Some(10), None);
    assert_eq!(
      build(&connection, id, 1).unwrap_err(),
      "Clip: 1 needed, 0 in stock"
    );

    connection
      .execute(
        "UPDATE junc_assembly_item SET quantity = NULL WHERE item_id = 1",
        (),
      )
      .unwrap();
    connection
      .execute("DELETE FROM junc_assembly_item WHERE item_id = 2", ())
      .unwrap();
    assert_eq!(build(&connection, id, 3), Ok(3));
    assert_eq!(stocks(&connection, id), (Some(3), Some(7), None));
    assert_eq!(unbuild(&connection, id, 1), Ok(2));
    assert_eq!(stocks(&connection, id), (Some(2), Some(8), None));
  }

  #[test]
  fn build_refuses_quantity_below_1_and_empty_recipe() {
    let connection = database();
    let id = kit(&connection, Some(3), Some(10), Some(5));
    assert!(build(&connection, id, 0).is_err());
    assert!(build(&connection, id, -1).is_err());
    assert!(unbuild(&connection, id, 0).is_err());
    assert_eq!(stocks(&connection, id), (Some(3), Some(10), Some(5)));

    let mut empty = input(vec![]);
    empty.assembly.sku = Some("ASM-2".into());
    let empty = create(&connection, empty, None).unwrap();
    assert_eq!(build(&connection, empty, 1).unwrap_err(), NO_ITEMS);
    assert_eq!(build(&connection, 42, 1).unwrap_err(), not_found(42));
  }

  #[test]
  fn unbuild_adds_items_and_takes_kits() {
    let connection = database();
    let id = kit(&connection, Some(3), Some(0), None);
    assert_eq!(unbuild(&connection, id, 2), Ok(1));
    assert_eq!(stocks(&connection, id), (Some(1), Some(4), Some(2)));
  }

  #[test]
  fn unbuild_refuses_quantity_above_kit_stock() {
    let connection = database();
    let id = kit(&connection, Some(3), Some(0), Some(0));
    assert_eq!(
      unbuild(&connection, id, 4).unwrap_err(),
      "Brake kit: 4 to unbuild, 3 in stock"
    );
    assert_eq!(stocks(&connection, id), (Some(3), Some(0), Some(0)));

    connection
      .execute("UPDATE assembly SET quantity = NULL WHERE id = ?1", (id,))
      .unwrap();
    assert_eq!(
      unbuild(&connection, id, 1).unwrap_err(),
      "Brake kit: 1 to unbuild, 0 in stock"
    );
  }

  #[test]
  fn unbuild_of_all_kits_gives_0() {
    let connection = database();
    let id = kit(&connection, Some(3), Some(0), Some(0));
    assert_eq!(unbuild(&connection, id, 3), Ok(0));
    assert_eq!(stocks(&connection, id), (Some(0), Some(6), Some(3)));
  }

  #[test]
  fn refuses_quantity_above_max() {
    let connection = database();
    let id = kit(&connection, Some(i64::MAX), Some(i64::MAX), Some(i64::MAX));
    let error = format!("The quantity must be {MAX_QUANTITY} or less");
    assert_eq!(build(&connection, id, MAX_QUANTITY + 1).unwrap_err(), error);
    assert_eq!(build(&connection, id, i64::MAX).unwrap_err(), error);
    assert_eq!(unbuild(&connection, id, i64::MAX).unwrap_err(), error);
    assert_eq!(
      stocks(&connection, id),
      (Some(i64::MAX), Some(i64::MAX), Some(i64::MAX))
    );
  }

  /// Huge part quantities or stock refuse a build or unbuild and move nothing,
  /// also in a release build (no wrap around).
  #[test]
  fn huge_values_refuse_build_and_unbuild() {
    let connection = database();
    let id = kit(&connection, Some(0), Some(10), Some(10));
    connection
      .execute(
        "UPDATE junc_assembly_item SET quantity = ?1 WHERE item_id = 1",
        (i64::MAX / 2 + 1,),
      )
      .unwrap();
    assert_eq!(build(&connection, id, 2).unwrap_err(), TOO_LARGE);
    assert_eq!(stocks(&connection, id), (Some(0), Some(10), Some(10)));

    connection
      .execute(
        "UPDATE junc_assembly_item SET quantity = 1 WHERE item_id = 1",
        (),
      )
      .unwrap();
    connection
      .execute(
        "UPDATE assembly SET quantity = ?1 WHERE id = ?2",
        (i64::MAX, id),
      )
      .unwrap();
    assert_eq!(build(&connection, id, 1).unwrap_err(), TOO_LARGE);
    assert_eq!(
      stocks(&connection, id),
      (Some(i64::MAX), Some(10), Some(10))
    );

    connection
      .execute("UPDATE item SET quantity = ?1 WHERE id = 2", (i64::MAX,))
      .unwrap();
    assert_eq!(unbuild(&connection, id, 1).unwrap_err(), TOO_LARGE);
    assert_eq!(
      stocks(&connection, id),
      (Some(i64::MAX), Some(10), Some(i64::MAX))
    );
  }

  #[test]
  fn archived_item_only_on_stored_lines() {
    let connection = database();
    let id = create(&connection, input(vec![line(1, 2)]), None).unwrap();
    connection
      .execute("UPDATE item SET archived = 1", ())
      .unwrap();
    assert_eq!(
      create(&connection, input(vec![line(2, 1)]), None).unwrap_err(),
      "Clip is archived."
    );

    // Stored line of Pad stays valid; a new line of Clip does not.
    let mut kept = input(vec![line(1, 3)]);
    kept.assembly.id = id;
    update(&connection, kept).unwrap();
    let mut added = input(vec![line(1, 3), line(2, 1)]);
    added.assembly.id = id;
    assert_eq!(update(&connection, added).unwrap_err(), "Clip is archived.");
    let lines: Vec<(i64, i64)> = one(&connection, id)
      .items
      .iter()
      .map(|l| (l.item.id, l.quantity))
      .collect();
    assert_eq!(lines, vec![(1, 3)]);
  }

  #[test]
  fn archived_assembly_refuses_save_and_kit_moves() {
    use crate::backend::db::tables::archive::ARCHIVED_RECORD;
    let connection = database();
    let id = kit(&connection, Some(2), Some(10), Some(5));
    connection
      .execute("UPDATE assembly SET archived = 1 WHERE id = ?1", (id,))
      .unwrap();
    let mut renamed = input(vec![line(1, 2), line(2, 1)]);
    renamed.assembly.id = id;
    renamed.assembly.name = "Other kit".into();
    assert_eq!(update(&connection, renamed).unwrap_err(), ARCHIVED_RECORD);
    assert_eq!(one(&connection, id).assembly.name, "Brake kit");
    assert_eq!(build(&connection, id, 1).unwrap_err(), ARCHIVED_RECORD);
    assert_eq!(
      unbuild_active(&connection, id, 1).unwrap_err(),
      ARCHIVED_RECORD
    );
    assert_eq!(stocks(&connection, id), (Some(2), Some(10), Some(5)));
  }

  #[test]
  fn build_then_unbuild_gives_start_stock() {
    let connection = database();
    let id = kit(&connection, Some(2), Some(10), Some(5));
    build(&connection, id, 3).unwrap();
    unbuild(&connection, id, 3).unwrap();
    assert_eq!(stocks(&connection, id), (Some(2), Some(10), Some(5)));
  }
}
