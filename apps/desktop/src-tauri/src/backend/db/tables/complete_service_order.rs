//! Service orders together with their lines (the items, labour and assemblies
//! on the order, read from the `junc_service_order_item`,
//! `junc_service_order_labour` and `junc_service_order_assembly` junction
//! tables), their status, and the stock they take.
//!
//! ## Stock
//!
//! While an order is "En cours" or "Fini" it holds stock. Each line takes only
//! its own target: an item line takes its items from `item.quantity`, an
//! assembly line takes built kits from `assembly.quantity` (SS-258), and a
//! labour line takes nothing. A line never reads an assembly recipe, so a
//! return gives back exactly what a line took. Every change (creating,
//! editing, moving status, deleting) compares what an order holds before and
//! after, and moves only that difference: going back to "En attente" puts
//! stock back, and editing an "En cours" order takes or returns a difference.
//! Stock may go below zero; commands then return a warning for each item or
//! kit that is short, but still save.
//!
//! A service line (SS-266) points to a frozen service version and takes
//! items and kits of that version, each part quantity × line quantity (labour
//! nothing). A version never changes, so a return gives back what it took.
//!
//! Lines saved before SS-258 took recipe items: those items count as kits
//! built and then taken, so their return gives back kits.
//!
//! A "Fini" order is locked: it can't be edited or moved to another status.

use super::complete_assembly::{
  MAX_QUANTITY, TOO_LARGE, check_quantity, kit_stock, parts, short_parts,
};
use super::complete_service::{PRICE_EPSILON, newest_published_version};
use super::crud_tables::{Assembly, Item, Labour, Service, ServiceOrder};
use super::service_order_prices::{LinePrice, cents, cost_sql, current_price, version_price};
use crate::backend::db::service_migration::STATUS_VERSION;
use rusqlite::{Connection, Error, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use ts_rs::TS;

/// Ids of the rows in `so_status` (created by the schema). "En attente" is the
/// default and holds no stock.
pub(crate) const STATUS_WAITING: i64 = 1;
pub(crate) const STATUS_IN_PROGRESS: i64 = 2;
pub(crate) const STATUS_FINISHED: i64 = 3;
/// "Archivé" (SS-248): holds no stock, hidden from list.
pub(crate) const STATUS_ARCHIVED: i64 = 4;

/// Whether an order with this status has its stock taken.
fn holds_stock(status_id: i64) -> bool {
  status_id == STATUS_IN_PROGRESS || status_id == STATUS_FINISHED
}

/// Number of "En cours" orders with a line of assembly `assembly_id`. Kits
/// they hold were built from current lines of that assembly and go back to
/// kit stock on a return, so a change of those lines makes a later unbuild
/// give back other items. A "Fini" order never moves its stock again, so it
/// does not count.
pub(crate) fn orders_holding_assembly(
  connection: &Connection,
  assembly_id: i64,
) -> Result<i64, Error> {
  // Service lines (SS-266) hold kits of their version too.
  connection.query_row(
    &format!(
      "SELECT COUNT(DISTINCT line.service_order_id)
       FROM (SELECT service_order_id, assembly_id FROM junc_service_order_assembly
             UNION ALL
             SELECT service_line.service_order_id, part.assembly_id
             FROM junc_service_order_service AS service_line
             JOIN junc_service_assembly AS part ON part.service_id = service_line.service_id)
         AS line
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
  /// Frozen price, cost and discount (SS-266).
  price: LinePrice,
}

/// One labour on a service order and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderLabourLine {
  labour: Labour,
  quantity: i64,
  /// Frozen price, cost and discount (SS-266).
  price: LinePrice,
}

/// One assembly on a service order and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderAssemblyLine {
  assembly: Assembly,
  quantity: i64,
  /// Frozen price, cost and discount (SS-266).
  price: LinePrice,
}

/// Kind of a part of a service line: a line of its service version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PartKind {
  Labour,
  Item,
  Assembly,
}

/// One part of a service line, read-only on order.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServicePart {
  kind: PartKind,
  /// Id of labour, item or assembly.
  id: i64,
  name: String,
  sku: Option<String>,
  /// Quantity in one service.
  quantity: i64,
  /// `quantity` × quantity of service line.
  total_quantity: i64,
  /// Current cost of 1 unit of record (effective cost of an assembly);
  /// empty cost counts as 0.
  unit_cost: f64,
}

/// One service on a service order (SS-266): a frozen service version, its
/// quantity, and its parts.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderServiceLine {
  /// Service version row (`statusId` 4): name, `versionNumber`, final `price`.
  service: Service,
  quantity: i64,
  /// Frozen final price of version and cost of its parts; no discount.
  price: LinePrice,
  /// Labour, then items, then assemblies, each sorted by name.
  parts: Vec<ServicePart>,
  /// Newest version of this service while it is published; "Reset prices"
  /// moves line there. Empty: service is not published now.
  newest_version_id: Option<i64>,
}

/// A service order with all of its item, labour, assembly and service lines.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteServiceOrder {
  service_order: ServiceOrder,
  items: Vec<ServiceOrderItemLine>,
  labours: Vec<ServiceOrderLabourLine>,
  assemblies: Vec<ServiceOrderAssemblyLine>,
  /// Service lines (SS-266). Always sent; optional in TypeScript only.
  #[ts(optional)]
  services: Option<Vec<ServiceOrderServiceLine>>,
  /// Appointment of this order is new (SS-279): a web sync inserted it and
  /// nobody opened it or this order since. `false` for an order without
  /// appointment.
  is_new: bool,
}

/// An item, labour, assembly or service line to write to a service order.
/// `id` is id of item, labour, assembly or service version, depending on
/// list that contains line.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceOrderLineInput {
  id: i64,
  quantity: i64,
  /// Unit price set by hand (SS-266). Left out, or same as frozen price:
  /// line keeps its frozen price (a new line gets current price). Another
  /// value replaces it and marks line "Changed".
  #[serde(default)]
  #[ts(optional)]
  unit_price: Option<f64>,
}

/// A service order and its complete list of lines, sent by the frontend to
/// create or update an order. The lines replace all existing lines.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteServiceOrderInput {
  pub(crate) service_order: ServiceOrder,
  items: Vec<ServiceOrderLineInput>,
  labours: Vec<ServiceOrderLineInput>,
  assemblies: Vec<ServiceOrderLineInput>,
  /// Service lines (SS-266), `id` = service version id. Left out: an update
  /// keeps service lines of order, a create makes none.
  #[serde(default)]
  #[ts(optional)]
  services: Option<Vec<ServiceOrderLineInput>>,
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

/// Clears "New" of appointment of order `id` (SS-279), when its edit page
/// opens. An order without appointment, or an unknown id, changes nothing.
///
/// # Errors
///
/// Fails when database cannot be opened or written.
#[tauri::command]
pub(crate) fn mark_service_order_seen(id: i64) -> Result<(), String> {
  run(|transaction| mark_seen(transaction, id))
}

/// Clears `is_new` of appointment of order `service_order_id`; see
/// [`mark_service_order_seen`].
///
/// # Errors
///
/// Fails when database cannot be written.
fn mark_seen(connection: &Connection, service_order_id: i64) -> Result<(), Error> {
  connection.execute(
    "UPDATE appointment SET is_new = 0 WHERE service_order_id = ?1",
    (service_order_id,),
  )?;
  Ok(())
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
    insert_lines(transaction, id, &order, &StoredLines::new())?;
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
  run(|transaction| update(transaction, &order))
}

fn update(
  connection: &Connection,
  order: &CompleteServiceOrderInput,
) -> Result<ServiceOrderSaveResult, Error> {
  let id = order.service_order.id;
  ensure_not_finished(connection, id)?;
  let before = held_stock(connection, id)?;

  order.service_order.update(connection)?;
  let stored = stored_lines(connection, id)?;
  delete_lines(connection, id, order.services.is_some())?;
  insert_lines(connection, id, order, &stored)?;

  let warnings = move_stock(connection, &before, &held_stock(connection, id)?)?;
  Ok(ServiceOrderSaveResult { id, warnings })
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
  run(|transaction| delete(transaction, id))
}

fn delete(connection: &Connection, id: i64) -> Result<(), Error> {
  let order = read_order(connection, id)?.ok_or(Error::QueryReturnedNoRows)?;
  if order.status_id != STATUS_FINISHED {
    move_stock(connection, &held_stock(connection, id)?, &Stock::new())?;
  }
  delete_lines(connection, id, true)?;
  connection.execute(
    &format!("DELETE FROM {} WHERE id = ?1", ServiceOrder::TABLE),
    (id,),
  )?;
  Ok(())
}

/// Copies current prices again to each line of order `id` (SS-266, "Reset
/// prices"), in one transaction. Only while order is "En attente".
#[tauri::command]
pub(crate) fn reset_service_order_prices(id: i64) -> Result<(), String> {
  run(|transaction| reset_prices(transaction, id))
}

/// Item, labour and assembly lines get current values of their record. A
/// service line moves to newest published version of its service (or stays
/// on its version when service is not published) and gets its price. Lines
/// that move to same version become one line, with their quantities added.
/// Quantities stay; "changed" and "estimated" are cleared. An "En attente"
/// order holds no stock, so no stock moves.
fn reset_prices(connection: &Connection, id: i64) -> Result<(), Error> {
  let order = read_order(connection, id)?.ok_or(Error::QueryReturnedNoRows)?;
  if order.status_id != STATUS_WAITING {
    return Err(Error::ToSqlConversionFailure(
      "Prices can be reset only while the service order is En attente".into(),
    ));
  }

  let mut services: BTreeMap<i64, i64> = BTreeMap::new();
  for (&(table, target), &(quantity, _)) in &stored_lines(connection, id)? {
    if table == "service" {
      let version = newest_published_version(connection, target)?.unwrap_or(target);
      let total = services.entry(version).or_default();
      *total = total.checked_add(quantity).ok_or_else(too_large)?;
      continue;
    }
    let price = current_price(connection, table, target)?;
    connection.execute(
      &format!(
        "UPDATE junc_service_order_{table} SET unit_price = ?1, unit_cost = ?2,
           discount_amount = ?3, discount_percent = ?4, price_changed = 0,
           price_estimated = 0
         WHERE service_order_id = ?5 AND {table}_id = ?6"
      ),
      (
        price.unit_price,
        price.unit_cost,
        price.discount_amount,
        price.discount_percent,
        id,
        target,
      ),
    )?;
  }

  connection.execute(
    "DELETE FROM junc_service_order_service WHERE service_order_id = ?1",
    (id,),
  )?;
  for (version, quantity) in services {
    if quantity > MAX_QUANTITY {
      return Err(Error::ToSqlConversionFailure(
        format!("The quantity of service {version} must be {MAX_QUANTITY} or less").into(),
      ));
    }
    let price = version_price(connection, version)?;
    connection.execute(
      "INSERT INTO junc_service_order_service (service_order_id, service_id, quantity,
         unit_price, unit_cost, discount_amount, discount_percent)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
      (
        id,
        version,
        quantity,
        price.unit_price,
        price.unit_cost,
        price.discount_amount,
        price.discount_percent,
      ),
    )?;
  }
  Ok(())
}

// ---- Stock ------------------------------------------------------------------

/// What a line takes: items (item line) or built kits (assembly line).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
  Item,
  Kit,
}

impl Kind {
  /// Table whose `quantity` column holds this stock.
  fn table(self) -> &'static str {
    match self {
      Kind::Item => "item",
      Kind::Kit => "assembly",
    }
  }
}

/// Quantity of each item or kit (by kind and id) an order holds.
type Stock = BTreeMap<(Kind, i64), i64>;

/// What order `id` holds right now: nothing unless its status holds stock.
fn held_stock(connection: &Connection, id: i64) -> Result<Stock, Error> {
  let mut stock = Stock::new();
  match read_order(connection, id)? {
    Some(order) if holds_stock(order.status_id) => {}
    _ => return Ok(stock),
  }

  for kind in [Kind::Item, Kind::Kit] {
    let table = kind.table();
    let mut statement = connection.prepare(&format!(
      "SELECT {table}_id, quantity FROM junc_service_order_{table} WHERE service_order_id = ?1"
    ))?;
    let rows = statement.query_map((id,), |row| Ok((row.get(0)?, row.get(1)?)))?;
    for row in rows {
      let (target_id, quantity): (i64, i64) = row?;
      let held = stock.entry((kind, target_id)).or_default();
      *held = held.checked_add(quantity).ok_or_else(too_large)?;
    }

    // Service lines: items and kits of their version, part by part.
    let mut statement = connection.prepare(&format!(
      "SELECT part.{table}_id, part.quantity, line.quantity
       FROM junc_service_order_service AS line
       JOIN junc_service_{table} AS part ON part.service_id = line.service_id
       WHERE line.service_order_id = ?1"
    ))?;
    let rows = statement.query_map((id,), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    for row in rows {
      let (target_id, per_service, services): (i64, i64, i64) = row?;
      let quantity = per_service.checked_mul(services).ok_or_else(too_large)?;
      let held = stock.entry((kind, target_id)).or_default();
      *held = held.checked_add(quantity).ok_or_else(too_large)?;
    }
  }
  Ok(stock)
}

/// Gives back what an order held `before` and takes what it holds `after`,
/// changing each item or kit stock only by their difference. Returns a
/// warning for each item or kit that this change left below zero.
fn move_stock(
  connection: &Connection,
  before: &Stock,
  after: &Stock,
) -> Result<Vec<String>, Error> {
  let mut warnings = Vec::new();
  let keys: std::collections::BTreeSet<(Kind, i64)> =
    before.keys().chain(after.keys()).copied().collect();

  for key in keys {
    let taken = after
      .get(&key)
      .copied()
      .unwrap_or(0)
      .checked_sub(before.get(&key).copied().unwrap_or(0))
      .ok_or_else(too_large)?;
    if taken == 0 {
      continue;
    }
    let (kind, target_id) = key;
    let table = kind.table();
    // A missing stock quantity counts as 0.
    let (name, stock): (String, i64) = connection.query_row(
      &format!("SELECT name, COALESCE(quantity, 0) FROM {table} WHERE id = ?1"),
      (target_id,),
      |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let left = stock.checked_sub(taken).ok_or_else(too_large)?;
    connection.execute(
      &format!("UPDATE {table} SET quantity = ?1 WHERE id = ?2"),
      (left, target_id),
    )?;
    if taken > 0 && left < 0 {
      warnings.push(format!("{name}: {left} in stock"));
    }
  }
  Ok(warnings)
}

/// Error of stock math whose result does not fit in i64.
fn too_large() -> Error {
  Error::ToSqlConversionFailure(TOO_LARGE.into())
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

// ---- Shortage check (SS-258) ------------------------------------------------

/// Target of a new service order line that takes stock.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, TS)]
#[ts(export)]
pub enum StockKind {
  Item,
  Assembly,
}

/// A kit in stock that contains a missing item: "Unbuild N <kit>".
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KitOption {
  assembly_id: i64,
  name: String,
  /// Kits in stock, 1 or more.
  stock: i64,
  /// Kits to unbuild: smallest N that covers `missing`, else all kits in
  /// stock.
  unbuild: i64,
  /// Items that `unbuild` kits give back.
  gives: i64,
  /// Whether `gives` covers all of `missing`.
  covers: bool,
}

/// An item that blocks "Build N": `needed` for N kits, `stock` in stock.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShortItem {
  item_id: i64,
  name: String,
  needed: i64,
  stock: i64,
}

/// Stock of an item or assembly for a new line of `quantity`.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StockCheck {
  /// Stock now; empty stock counts as 0.
  stock: i64,
  /// `quantity - stock` when stock is short, else 0.
  missing: i64,
  /// Missing item: kits that contain it. Full covers first (by `unbuild`,
  /// then name), then partial covers (most items first, then name).
  kits: Vec<KitOption>,
  /// Missing kit: kits to build (= `missing`).
  build: i64,
  /// Missing kit: items short for `build` kits.
  build_short: Vec<ShortItem>,
  /// Missing kit: assembly has no items, so it can't be built. "Build N" is
  /// possible only when this is false and no item is short.
  recipe_empty: bool,
}

/// Checks stock for a new line of `quantity` × item or assembly `id`, before
/// a service order page adds it. Reads only. A new line has no held stock
/// (each target is on an order once), so order does not count.
#[tauri::command]
pub(crate) fn check_line_stock(
  kind: StockKind,
  id: i64,
  quantity: i64,
) -> Result<StockCheck, String> {
  check_stock(&open().map_err(|e| e.to_string())?, kind, id, quantity)
}

/// Stock check of one item or assembly part of a new service line.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServicePartStock {
  kind: StockKind,
  /// Id of item or assembly.
  id: i64,
  name: String,
  /// Part quantity × service line quantity.
  quantity: i64,
  check: StockCheck,
}

/// Checks stock of each item and assembly part of a new service line of
/// `quantity` × service version `id`, same as [`check_line_stock`] for each
/// part (SS-266). Labour parts take no stock and are left out. Reads only.
#[tauri::command]
pub(crate) fn check_service_line_stock(
  id: i64,
  quantity: i64,
) -> Result<Vec<ServicePartStock>, String> {
  check_service_stock(&open().map_err(|e| e.to_string())?, id, quantity)
}

fn check_service_stock(
  connection: &Connection,
  id: i64,
  quantity: i64,
) -> Result<Vec<ServicePartStock>, String> {
  check_quantity(quantity)?;
  ensure_version(connection, id).map_err(|e| e.to_string())?;
  let mut checks = Vec::new();
  for part in read_parts(connection, id, quantity).map_err(|e| e.to_string())? {
    let kind = match part.kind {
      PartKind::Labour => continue,
      PartKind::Item => StockKind::Item,
      PartKind::Assembly => StockKind::Assembly,
    };
    checks.push(ServicePartStock {
      kind,
      id: part.id,
      check: check_stock(connection, kind, part.id, part.total_quantity)?,
      name: part.name,
      quantity: part.total_quantity,
    });
  }
  Ok(checks)
}

fn check_stock(
  connection: &Connection,
  kind: StockKind,
  id: i64,
  quantity: i64,
) -> Result<StockCheck, String> {
  check_quantity(quantity)?;
  let stock = match kind {
    StockKind::Item => item_stock(connection, id)?,
    StockKind::Assembly => kit_stock(connection, id)?.1,
  };
  let missing = quantity.checked_sub(stock).ok_or(TOO_LARGE)?.max(0);
  let mut check = StockCheck {
    stock,
    missing,
    kits: Vec::new(),
    build: 0,
    build_short: Vec::new(),
    recipe_empty: false,
  };
  if missing == 0 {
    return Ok(check);
  }
  match kind {
    StockKind::Item => check.kits = kits_with_item(connection, id, missing)?,
    StockKind::Assembly => {
      let parts = parts(connection, id)?;
      check.build = missing;
      check.recipe_empty = parts.is_empty();
      check.build_short = short_parts(&parts, missing)?
        .into_iter()
        .map(|(part, needed)| ShortItem {
          item_id: part.item_id,
          name: part.name.clone(),
          needed,
          stock: part.stock,
        })
        .collect();
    }
  }
  Ok(check)
}

fn item_stock(connection: &Connection, id: i64) -> Result<i64, String> {
  connection
    .query_row(
      "SELECT COALESCE(quantity, 0) FROM item WHERE id = ?1",
      (id,),
      |row| row.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())?
    .ok_or_else(|| format!("Item {id} not found"))
}

/// Kits in stock that contain item `item_id`, with what unbuild of them gives
/// against `missing` items, in [`StockCheck::kits`] order.
fn kits_with_item(
  connection: &Connection,
  item_id: i64,
  missing: i64,
) -> Result<Vec<KitOption>, String> {
  let rows: Vec<(i64, String, i64, i64)> = err_wrap(|| {
    let mut statement = connection.prepare(
      "SELECT assembly.id, assembly.name, assembly.quantity, COALESCE(line.quantity, 1)
       FROM junc_assembly_item AS line JOIN assembly ON assembly.id = line.assembly_id
       WHERE line.item_id = ?1 AND assembly.quantity > 0 AND COALESCE(line.quantity, 1) > 0",
    )?;
    statement
      .query_map((item_id,), |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
      })?
      .collect()
  })?;
  let mut kits = Vec::new();
  for (assembly_id, name, stock, per_kit) in rows {
    // Smallest N with N × per_kit >= missing (missing >= 1), at most kit stock.
    let unbuild = ((missing - 1) / per_kit + 1).min(stock);
    let gives = unbuild.checked_mul(per_kit).ok_or(TOO_LARGE)?;
    kits.push(KitOption {
      assembly_id,
      name,
      stock,
      unbuild,
      gives,
      covers: gives >= missing,
    });
  }
  kits.sort_by(|a, b| {
    b.covers.cmp(&a.covers).then_with(|| {
      if a.covers {
        a.unbuild.cmp(&b.unbuild)
      } else {
        b.gives.cmp(&a.gives)
      }
      .then_with(|| a.name.cmp(&b.name))
    })
  });
  Ok(kits)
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

/// Reads item, labour, assembly and service lines of `order`.
fn with_lines(connection: &Connection, order: ServiceOrder) -> Result<CompleteServiceOrder, Error> {
  Ok(CompleteServiceOrder {
    items: read_lines(connection, order.id, "item", |row| {
      Ok(ServiceOrderItemLine {
        item: Item::from_row(row)?,
        quantity: row.get("line_quantity")?,
        price: line_price(row)?,
      })
    })?,
    labours: read_lines(connection, order.id, "labour", |row| {
      Ok(ServiceOrderLabourLine {
        labour: Labour::from_row(row)?,
        quantity: row.get("line_quantity")?,
        price: line_price(row)?,
      })
    })?,
    assemblies: read_lines(connection, order.id, "assembly", |row| {
      Ok(ServiceOrderAssemblyLine {
        assembly: Assembly::from_row(row)?,
        quantity: row.get("line_quantity")?,
        price: line_price(row)?,
      })
    })?,
    services: Some(read_service_lines(connection, order.id)?),
    is_new: is_new(connection, order.id)?,
    service_order: order,
  })
}

/// Whether appointment of order `service_order_id` is new (SS-279); `false`
/// when order has no appointment.
///
/// # Errors
///
/// Fails when database cannot be read.
fn is_new(connection: &Connection, service_order_id: i64) -> Result<bool, Error> {
  connection.query_row(
    "SELECT EXISTS (SELECT 1 FROM appointment WHERE service_order_id = ?1 AND is_new = 1)",
    (service_order_id,),
    |row| row.get(0),
  )
}

/// Line columns that [`read_lines`] adds after `<table>.*`, with an alias:
/// `item` also has a `quantity` column (stock), and others may get one.
const LINE_COLUMNS_SQL: &str = "line.quantity AS line_quantity,
  line.unit_price AS line_unit_price, line.unit_cost AS line_unit_cost,
  line.discount_amount AS line_discount_amount,
  line.discount_percent AS line_discount_percent,
  line.price_changed AS line_price_changed, line.price_estimated AS line_price_estimated";

/// Frozen values of a row of [`read_lines`]. An empty price or cost (a line
/// written by SQL, not by this module) counts as 0.
fn line_price(row: &Row<'_>) -> Result<LinePrice, Error> {
  Ok(LinePrice {
    unit_price: row.get::<_, Option<f64>>("line_unit_price")?.unwrap_or(0.0),
    unit_cost: row.get::<_, Option<f64>>("line_unit_cost")?.unwrap_or(0.0),
    discount_amount: row.get("line_discount_amount")?,
    discount_percent: row.get("line_discount_percent")?,
    price_changed: row.get("line_price_changed")?,
    price_estimated: row.get("line_price_estimated")?,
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
  let mut statement = connection.prepare(&format!(
    "SELECT {table}.*, {LINE_COLUMNS_SQL}
     FROM junc_service_order_{table} AS line
     JOIN {table} ON {table}.id = line.{table}_id
     WHERE line.service_order_id = ?1
     ORDER BY {table}.name"
  ))?;
  statement
    .query_map((id,), map)?
    .collect::<Result<Vec<_>, _>>()
}

/// Service lines of order `id` with their parts, sorted by service name.
fn read_service_lines(
  connection: &Connection,
  id: i64,
) -> Result<Vec<ServiceOrderServiceLine>, Error> {
  let read: Vec<(Service, i64, LinePrice)> = read_lines(connection, id, "service", |row| {
    Ok((
      Service::from_row(row)?,
      row.get("line_quantity")?,
      line_price(row)?,
    ))
  })?;
  read
    .into_iter()
    .map(|(service, quantity, price)| {
      Ok(ServiceOrderServiceLine {
        parts: read_parts(connection, service.id, quantity)?,
        newest_version_id: newest_published_version(connection, service.id)?,
        service,
        quantity,
        price,
      })
    })
    .collect()
}

/// Lines of service version `id` as parts of a service line of `quantity`:
/// labour, then items, then assemblies, each sorted by name.
pub(crate) fn read_parts(
  connection: &Connection,
  id: i64,
  quantity: i64,
) -> Result<Vec<ServicePart>, Error> {
  let mut parts = Vec::new();
  for (kind, table) in [
    (PartKind::Labour, "labour"),
    (PartKind::Item, "item"),
    (PartKind::Assembly, "assembly"),
  ] {
    let cost = cost_sql(table, "target");
    let mut statement = connection.prepare(&format!(
      "SELECT target.id, target.name, target.sku, part.quantity, COALESCE({cost}, 0)
       FROM junc_service_{table} AS part JOIN {table} AS target ON target.id = part.{table}_id
       WHERE part.service_id = ?1 ORDER BY target.name"
    ))?;
    let rows = statement.query_map((id,), |row| {
      Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
      ))
    })?;
    for row in rows {
      let (part_id, name, sku, per_service, unit_cost): (i64, String, Option<String>, i64, f64) =
        row?;
      parts.push(ServicePart {
        kind,
        id: part_id,
        name,
        sku,
        quantity: per_service,
        total_quantity: per_service.checked_mul(quantity).ok_or_else(too_large)?,
        unit_cost,
      });
    }
  }
  Ok(parts)
}

/// Fails unless service `id` is a frozen version (status 4): a service line
/// never points to a working copy, whose lines change.
fn ensure_version(connection: &Connection, id: i64) -> Result<(), Error> {
  let status: Option<i64> = connection
    .query_row(
      "SELECT status_id FROM service WHERE id = ?1",
      (id,),
      |row| row.get(0),
    )
    .optional()?;
  if status != Some(STATUS_VERSION) {
    return Err(Error::ToSqlConversionFailure(
      format!("Service {id} is not a published service version").into(),
    ));
  }
  Ok(())
}

/// Fails unless version `id` is newest published version of its service: a
/// new service line never starts on an old version (Q41).
fn ensure_newest_version(connection: &Connection, id: i64) -> Result<(), Error> {
  if newest_published_version(connection, id)? != Some(id) {
    return Err(Error::ToSqlConversionFailure(
      format!("Service version {id} is not the newest published version of its service").into(),
    ));
  }
  Ok(())
}

// ---- Frozen prices (SS-266) -------------------------------------------------

/// Line tables of an order: `junc_service_order_<table>`, target column
/// `<table>_id`.
const LINE_TABLES: [&str; 4] = ["item", "labour", "assembly", "service"];

/// Lines saved on an order, by (line table, target id): quantity and frozen
/// values.
pub(crate) type StoredLines = HashMap<(&'static str, i64), (i64, LinePrice)>;

/// One line of an order as it is saved (or would be saved).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResolvedLine {
  /// Line table: item, labour, assembly or service.
  pub(crate) table: &'static str,
  /// Id of item, labour, assembly or service version.
  pub(crate) target: i64,
  pub(crate) quantity: i64,
  pub(crate) price: LinePrice,
}

/// Lines saved on order `id` (none for an unknown id).
pub(crate) fn stored_lines(connection: &Connection, id: i64) -> Result<StoredLines, Error> {
  let mut stored = StoredLines::new();
  for table in LINE_TABLES {
    let mut statement = connection.prepare(&format!(
      "SELECT line.{table}_id, {LINE_COLUMNS_SQL}
       FROM junc_service_order_{table} AS line WHERE line.service_order_id = ?1"
    ))?;
    let rows = statement.query_map((id,), |row| {
      Ok((row.get(0)?, row.get("line_quantity")?, line_price(row)?))
    })?;
    for row in rows {
      let (target, quantity, price): (i64, i64, LinePrice) = row?;
      stored.insert((table, target), (quantity, price));
    }
  }
  Ok(stored)
}

/// Lines of `order` with their frozen values: a line already in `stored`
/// keeps its values, a new line gets current values (record) or price of its
/// version (service, which must be newest published version). A unit price
/// in input (0 or more, rounded to cents) that differs from frozen price
/// replaces it, sets "changed" and clears "estimated". Services left out of
/// input: lines in `stored` stay as they are.
pub(crate) fn resolve_lines(
  connection: &Connection,
  order: &CompleteServiceOrderInput,
  stored: &StoredLines,
) -> Result<Vec<ResolvedLine>, Error> {
  let mut resolved = Vec::new();
  let kept_services: Vec<ServiceOrderLineInput>;
  let services = match &order.services {
    Some(services) => services,
    None => {
      kept_services = stored
        .iter()
        .filter(|((table, _), _)| *table == "service")
        .map(|((_, target), (quantity, _))| ServiceOrderLineInput {
          id: *target,
          quantity: *quantity,
          unit_price: None,
        })
        .collect();
      &kept_services
    }
  };
  for (table, lines) in [
    ("item", &order.items),
    ("labour", &order.labours),
    ("assembly", &order.assemblies),
    ("service", services),
  ] {
    for line in lines {
      let mut price = match stored.get(&(table, line.id)) {
        Some((_, price)) => *price,
        None if table == "service" => {
          ensure_version(connection, line.id)?;
          ensure_newest_version(connection, line.id)?;
          version_price(connection, line.id)?
        }
        None => current_price(connection, table, line.id)?,
      };
      if let Some(unit_price) = line.unit_price {
        if !unit_price.is_finite() || unit_price < 0.0 {
          return Err(Error::ToSqlConversionFailure(
            format!("The price of {table} {} must be 0 or more", line.id).into(),
          ));
        }
        let unit_price = cents(unit_price);
        if (unit_price - price.unit_price).abs() >= PRICE_EPSILON {
          price.unit_price = unit_price;
          price.price_changed = true;
          price.price_estimated = false;
        }
      }
      resolved.push(ResolvedLine {
        table,
        target: line.id,
        quantity: line.quantity,
        price,
      });
    }
  }
  resolved.sort_by_key(|line| (line.table, line.target));
  Ok(resolved)
}

/// Inserts the lines of `order` for the service order `id`, with frozen values
/// from `stored` or current ones (see [`resolve_lines`]). Service lines are
/// written only when `order` has them.
fn insert_lines(
  connection: &Connection,
  id: i64,
  order: &CompleteServiceOrderInput,
  stored: &StoredLines,
) -> Result<(), Error> {
  for line in resolve_lines(connection, order, stored)? {
    if line.table == "service" && order.services.is_none() {
      continue;
    }
    let table = line.table;
    let price = line.price;
    connection.execute(
      &format!(
        "INSERT INTO junc_service_order_{table} (service_order_id, {table}_id, quantity,
           unit_price, unit_cost, discount_amount, discount_percent, price_changed,
           price_estimated)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
      ),
      (
        id,
        line.target,
        line.quantity,
        price.unit_price,
        price.unit_cost,
        price.discount_amount,
        price.discount_percent,
        price.price_changed,
        price.price_estimated,
      ),
    )?;
  }
  Ok(())
}

/// Deletes all item, labour and assembly lines of service order `id`,
/// and its service lines when `services` is true.
fn delete_lines(connection: &Connection, id: i64, services: bool) -> Result<(), Error> {
  let mut tables = vec![
    "junc_service_order_item",
    "junc_service_order_labour",
    "junc_service_order_assembly",
  ];
  if services {
    tables.push("junc_service_order_service");
  }
  for table in tables {
    connection.execute(
      &format!("DELETE FROM {table} WHERE service_order_id = ?1"),
      (id,),
    )?;
  }
  Ok(())
}

/// Rejects quantities below 1 or above [`MAX_QUANTITY`] and an item, labour,
/// assembly or service version that occurs twice.
fn validate_lines(order: &CompleteServiceOrderInput) -> Result<(), String> {
  let no_services = Vec::new();
  for (kind, lines) in [
    ("item", &order.items),
    ("labour", &order.labours),
    ("assembly", &order.assemblies),
    ("service", order.services.as_ref().unwrap_or(&no_services)),
  ] {
    let mut seen = HashSet::new();
    for line in lines {
      if line.quantity < 1 {
        return Err(format!(
          "The quantity of {kind} {} must be 1 or more",
          line.id
        ));
      }
      if line.quantity > MAX_QUANTITY {
        return Err(format!(
          "The quantity of {kind} {} must be {MAX_QUANTITY} or less",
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
  /// - assembly 1 "Assembly" (2 kits in stock), made of 2 × item 1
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
         INSERT INTO assembly (id, name, quantity) VALUES (1, 'Assembly', 2);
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

  fn kits(connection: &Connection, assembly_id: i64) -> i64 {
    connection
      .query_row(
        "SELECT quantity FROM assembly WHERE id = ?1",
        (assembly_id,),
        |r| r.get(0),
      )
      .unwrap()
  }

  /// Stock of item 1, item 2 and kit 1.
  fn all_stock(connection: &Connection) -> (i64, i64, i64) {
    (
      stock(connection, 1),
      stock(connection, 2),
      kits(connection, 1),
    )
  }

  fn line(id: i64, quantity: i64) -> ServiceOrderLineInput {
    ServiceOrderLineInput {
      id,
      quantity,
      unit_price: None,
    }
  }

  /// Saves order 1 with these lines and 3 × labour 1, as update command does.
  fn save(
    connection: &Connection,
    items: Vec<ServiceOrderLineInput>,
    assemblies: Vec<ServiceOrderLineInput>,
  ) -> Vec<String> {
    let input = CompleteServiceOrderInput {
      service_order: read(connection, 1).service_order,
      items,
      labours: vec![line(1, 3)],
      assemblies,
      services: None,
    };
    validate_lines(&input).unwrap();
    update(connection, &input).unwrap().warnings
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
  fn order_is_new_until_seen() {
    let connection = seeded();

    connection
      .execute_batch(
        "INSERT INTO service_order (id, date_created) VALUES (2, '2026-01-01');
         INSERT INTO appointment (id, date_taken, date_occurring, time_occurring,
           service_order_id, is_new)
           VALUES (1, '2026-01-01', '2026-01-02', '09:00', 1, 1);",
      )
      .unwrap();

    assert!(read(&connection, 1).is_new);
    // Order 2 has no appointment.
    assert!(!read(&connection, 2).is_new);

    mark_seen(&connection, 2).unwrap();
    assert!(read(&connection, 1).is_new);

    mark_seen(&connection, 1).unwrap();
    assert!(!read(&connection, 1).is_new);
  }

  #[test]
  fn in_progress_takes_kits_and_no_recipe_items() {
    let connection = seeded();
    // 2 × item 1 for item line, 1 kit for assembly line, no recipe item.
    assert!(
      change_status(&connection, 1, STATUS_IN_PROGRESS)
        .unwrap()
        .is_empty()
    );
    assert_eq!(all_stock(&connection), (8, 1, 1));

    // Finishing takes nothing more.
    change_status(&connection, 1, STATUS_FINISHED).unwrap();
    assert_eq!(all_stock(&connection), (8, 1, 1));
  }

  #[test]
  fn item_line_takes_only_its_item_and_labour_nothing() {
    let connection = seeded();
    save(&connection, vec![line(2, 1)], vec![]);
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    assert_eq!(read(&connection, 1).labours.len(), 1);
    assert_eq!(all_stock(&connection), (10, 0, 2));
  }

  #[test]
  fn going_back_to_waiting_returns_stock() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));
  }

  #[test]
  fn archiving_returns_stock_and_finished_orders_cannot_be_archived() {
    // Restore goes back to "En attente" (SS-248).
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    change_status(&connection, 1, STATUS_ARCHIVED).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));

    change_status(&connection, 1, STATUS_FINISHED).unwrap();
    assert!(change_status(&connection, 1, STATUS_ARCHIVED).is_err());
  }

  #[test]
  fn finished_orders_are_locked() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_FINISHED).unwrap();
    assert!(change_status(&connection, 1, STATUS_IN_PROGRESS).is_err());
    assert!(ensure_not_finished(&connection, 1).is_err());
    let input = CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![],
      labours: vec![],
      assemblies: vec![],
      services: None,
    };
    assert!(update(&connection, &input).is_err());
    // Delete of a "Fini" order keeps its stock used.
    delete(&connection, 1).unwrap();
    assert_eq!(all_stock(&connection), (8, 1, 1));
  }

  #[test]
  fn editing_in_progress_moves_only_the_difference_and_warns_when_short() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();

    // Now 1 × item 1, no kit, and 3 × item 2, which only has 1 in stock.
    let warnings = save(&connection, vec![line(1, 1), line(2, 3)], vec![]);

    // Item 1: 2 held before, 1 now. Kit: 1 held before, 0 now.
    assert_eq!(all_stock(&connection), (9, -2, 2)); // allowed, with a warning
    assert_eq!(warnings, vec!["A item: -2 in stock".to_string()]);
  }

  #[test]
  fn quantity_edit_of_kit_line_moves_only_the_difference() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    assert!(save(&connection, vec![line(1, 2)], vec![line(1, 2)]).is_empty());
    assert_eq!(all_stock(&connection), (8, 1, 0));
    save(&connection, vec![line(1, 2)], vec![line(1, 1)]);
    assert_eq!(all_stock(&connection), (8, 1, 1));
  }

  #[test]
  fn kit_below_zero_gives_a_warning() {
    let connection = seeded();
    connection
      .execute("UPDATE assembly SET quantity = 0 WHERE id = 1", ())
      .unwrap();
    let warnings = change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    assert_eq!(warnings, vec!["Assembly: -1 in stock".to_string()]);
    assert_eq!(kits(&connection, 1), -1);

    // Empty kit stock counts as 0.
    connection
      .execute("UPDATE assembly SET quantity = NULL WHERE id = 1", ())
      .unwrap();
    let warnings = save(&connection, vec![line(1, 2)], vec![line(1, 2)]);
    assert_eq!(warnings, vec!["Assembly: -1 in stock".to_string()]);
  }

  /// J8 return rule. On dev before SS-258 a return gave back current recipe.
  #[test]
  fn recipe_change_while_in_progress_does_not_change_return() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    // Backend refuses this change (complete_assembly), so SQL makes it.
    connection
      .execute_batch(
        "UPDATE junc_assembly_item SET quantity = 5 WHERE assembly_id = 1;
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (1, 2, 1);",
      )
      .unwrap();
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));
  }

  /// Old order: "En cours" before SS-258, so its assembly line took 1 × 2 of
  /// item 1 (plus 2 × item 1 of its item line). Those recipe items count as
  /// a kit built and taken: a return gives back a kit, not items.
  #[test]
  fn old_line_returns_a_kit() {
    let connection = seeded();
    connection
      .execute_batch(
        "UPDATE item SET quantity = 6 WHERE id = 1;
         UPDATE service_order SET status_id = 2 WHERE id = 1;",
      )
      .unwrap();
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(all_stock(&connection), (8, 1, 3));
    // Next take uses kits.
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    assert_eq!(all_stock(&connection), (6, 1, 2));
  }

  #[test]
  fn delete_of_in_progress_order_returns_its_kits() {
    let connection = seeded();
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    delete(&connection, 1).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));
    assert!(read_order(&connection, 1).unwrap().is_none());
  }

  #[test]
  fn rejects_bad_lines() {
    let line = |id, quantity| ServiceOrderLineInput {
      id,
      quantity,
      unit_price: None,
    };
    let input = |items, labours| CompleteServiceOrderInput {
      service_order: ServiceOrder::default(),
      items,
      labours,
      assemblies: vec![],
      services: None,
    };
    assert!(validate_lines(&input(vec![line(1, 0)], vec![])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1), line(1, 2)], vec![])).is_err());
    assert!(validate_lines(&input(vec![], vec![line(1, 1), line(1, 2)])).is_err());
    assert!(validate_lines(&input(vec![], vec![line(1, 0)])).is_err());
    assert!(validate_lines(&input(vec![line(1, 1)], vec![line(1, 2)])).is_ok());
    assert!(validate_lines(&input(vec![line(1, MAX_QUANTITY)], vec![])).is_ok());
    assert_eq!(
      validate_lines(&input(vec![line(1, MAX_QUANTITY + 1)], vec![])).unwrap_err(),
      format!("The quantity of item 1 must be {MAX_QUANTITY} or less")
    );
    assert!(validate_lines(&input(vec![], vec![line(1, i64::MAX)])).is_err());
  }

  /// Huge stock refuses a take and moves nothing, also in a release build
  /// (no wrap around).
  #[test]
  fn huge_stock_refuses_take() {
    let connection = seeded();
    connection
      .execute("UPDATE item SET quantity = ?1 WHERE id = 1", (i64::MIN,))
      .unwrap();
    let error = change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap_err();
    assert_eq!(error.to_string(), TOO_LARGE);
    assert_eq!(stock(&connection, 1), i64::MIN);
  }

  // ---- check_line_stock (SS-258) ----

  /// `seeded` plus kits that contain item 2 "A item" (stock 1), and item 3
  /// "Lone item" (stock 0) in no kit.
  fn with_kits() -> Connection {
    let connection = seeded();
    connection
      .execute_batch(
        "INSERT INTO item (id, name, quantity) VALUES (3, 'Lone item', NULL);
         INSERT INTO assembly (id, name, quantity) VALUES
           (2, 'Big kit', 1), (3, 'Small kit', 5), (4, 'Pair kit', 3),
           (5, 'Another pair', 2), (6, 'Tiny kit', 1), (7, 'Zero kit', 0), (8, 'Empty kit', NULL);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
           (2, 2, 3), (2, 1, 1), (3, 2, 1), (4, 2, 2), (5, 2, 2), (6, 2, NULL),
           (7, 2, 1), (8, 2, 1);",
      )
      .unwrap();
    connection
  }

  fn check(kind: StockKind, id: i64, quantity: i64) -> StockCheck {
    check_stock(&with_kits(), kind, id, quantity).unwrap()
  }

  #[test]
  fn check_line_stock_gives_0_missing_when_stock_is_enough() {
    let item = check(StockKind::Item, 1, 10);
    assert_eq!((item.stock, item.missing, item.kits.len()), (10, 0, 0));
    let kit = check(StockKind::Assembly, 1, 2);
    assert_eq!((kit.stock, kit.missing, kit.build), (2, 0, 0));
    assert!(check_stock(&with_kits(), StockKind::Item, 1, 0).is_err());
    assert!(check_stock(&with_kits(), StockKind::Item, 42, 1).is_err());
  }

  #[test]
  fn check_line_stock_lists_kits_of_a_short_item_in_order() {
    // 5 needed, 1 in stock: 4 missing.
    let check = check(StockKind::Item, 2, 5);
    assert_eq!((check.stock, check.missing), (1, 4));
    let kits: Vec<(&str, i64, i64, bool)> = check
      .kits
      .iter()
      .map(|kit| (kit.name.as_str(), kit.unbuild, kit.gives, kit.covers))
      .collect();
    assert_eq!(
      kits,
      vec![
        // Full covers by smallest N, then name.
        ("Another pair", 2, 4, true),
        ("Pair kit", 2, 4, true),
        ("Small kit", 4, 4, true),
        // Partial covers: all kits in stock, most items first.
        ("Big kit", 1, 3, false),
        ("Tiny kit", 1, 1, false),
      ]
    );
    assert_eq!((check.kits[0].assembly_id, check.kits[0].stock), (5, 2));
  }

  #[test]
  fn check_line_stock_skips_kits_with_no_stock() {
    let check = check(StockKind::Item, 2, 2);
    let names: Vec<&str> = check.kits.iter().map(|kit| kit.name.as_str()).collect();
    assert!(!names.contains(&"Zero kit"));
    assert!(!names.contains(&"Empty kit"));
    assert_eq!(names.len(), 5);
  }

  #[test]
  fn check_line_stock_gives_no_kit_for_item_in_no_kit() {
    let check = check(StockKind::Item, 3, 1);
    assert_eq!((check.stock, check.missing), (0, 1));
    assert!(check.kits.is_empty());
  }

  #[test]
  fn check_line_stock_builds_missing_kits_also_below_zero() {
    let short = check(StockKind::Assembly, 1, 5);
    assert_eq!((short.stock, short.missing, short.build), (2, 3, 3));
    assert!(short.build_short.is_empty());
    assert!(short.kits.is_empty());
    assert!(!short.recipe_empty);

    let connection = with_kits();
    connection
      .execute("UPDATE assembly SET quantity = -2 WHERE id = 1", ())
      .unwrap();
    let below = check_stock(&connection, StockKind::Assembly, 1, 1).unwrap();
    assert_eq!((below.stock, below.missing, below.build), (-2, 3, 3));
  }

  #[test]
  fn check_line_stock_names_item_that_blocks_build() {
    // 6 kits to build need 12 × item 1, 10 in stock.
    let check = check(StockKind::Assembly, 1, 8);
    assert_eq!(check.build, 6);
    assert_eq!(
      check.build_short,
      vec![ShortItem {
        item_id: 1,
        name: "B item".into(),
        needed: 12,
        stock: 10,
      }]
    );
  }

  #[test]
  fn check_line_stock_flags_kit_with_no_items() {
    // "Zero kit" (7) loses its only item: no "Build N" for it.
    let connection = with_kits();
    connection
      .execute("DELETE FROM junc_assembly_item WHERE assembly_id = 7", ())
      .unwrap();
    let empty = check_stock(&connection, StockKind::Assembly, 7, 2).unwrap();
    assert_eq!((empty.missing, empty.build), (2, 2));
    assert!(empty.recipe_empty);
    assert!(empty.build_short.is_empty());
    // Enough stock: no check of recipe.
    let enough = check_stock(&connection, StockKind::Assembly, 2, 1).unwrap();
    assert!(!enough.recipe_empty);
  }

  /// Huge values give an error, never a wrapped number.
  #[test]
  fn check_line_stock_refuses_huge_values() {
    let connection = with_kits();
    let error = format!("The quantity must be {MAX_QUANTITY} or less");
    for kind in [StockKind::Item, StockKind::Assembly] {
      assert_eq!(
        check_stock(&connection, kind, 1, MAX_QUANTITY + 1).unwrap_err(),
        error
      );
      assert_eq!(
        check_stock(&connection, kind, 1, i64::MAX).unwrap_err(),
        error
      );
    }

    // quantity - stock overflows.
    connection
      .execute("UPDATE item SET quantity = ?1 WHERE id = 1", (i64::MIN,))
      .unwrap();
    assert_eq!(
      check_stock(&connection, StockKind::Item, 1, 1).unwrap_err(),
      TOO_LARGE
    );

    // Part quantity × kits to build overflows.
    connection
      .execute(
        "UPDATE junc_assembly_item SET quantity = ?1 WHERE assembly_id = 1",
        (i64::MAX,),
      )
      .unwrap();
    assert_eq!(
      check_stock(&connection, StockKind::Assembly, 1, 5).unwrap_err(),
      TOO_LARGE
    );

    // A huge part quantity: 1 kit covers all.
    connection
      .execute(
        "UPDATE junc_assembly_item SET quantity = ?1 WHERE assembly_id = 3",
        (i64::MAX,),
      )
      .unwrap();
    let small = check_stock(&connection, StockKind::Item, 2, MAX_QUANTITY)
      .unwrap()
      .kits
      .into_iter()
      .find(|kit| kit.name == "Small kit")
      .unwrap();
    assert_eq!(
      (small.unbuild, small.gives, small.covers),
      (1, i64::MAX, true)
    );
  }

  // ---- Service lines (SS-266) ----

  /// `seeded` plus published service 1 "Brake job" with version 2: 1 × labour
  /// 1, 3 × item 1 and 1 × assembly 1 (kit of 2 × item 1).
  fn with_service() -> Connection {
    let connection = seeded();
    connection
      .execute_batch(
        "INSERT INTO service (id, name, status_id) VALUES (1, 'Brake job', 2);
         INSERT INTO service (id, name, status_id, price, version_of, version_number)
           VALUES (2, 'Brake job', 4, 150.0, 1, 1);
         INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES (2, 1, 1, 80.0);
         INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES (2, 1, 3, 10.0);
         INSERT INTO junc_service_assembly (service_id, assembly_id, quantity, unit_price)
           VALUES (2, 1, 1, 40.0);",
      )
      .unwrap();
    connection
  }

  /// Saves order 1 with only these service lines (`None`: keeps them).
  fn save_services(
    connection: &Connection,
    services: Option<Vec<ServiceOrderLineInput>>,
  ) -> Vec<String> {
    let input = CompleteServiceOrderInput {
      service_order: read(connection, 1).service_order,
      items: vec![],
      labours: vec![],
      assemblies: vec![],
      services,
    };
    validate_lines(&input).unwrap();
    update(connection, &input).unwrap().warnings
  }

  #[test]
  fn reads_service_line_with_parts() {
    let connection = with_service();
    // Assembly 1 has no cost: 2 × item 1 at 4.0.
    connection
      .execute_batch(
        "UPDATE item SET cost = 4.0 WHERE id = 1;
         UPDATE labour SET cost = 30.0 WHERE id = 1;",
      )
      .unwrap();
    save_services(&connection, Some(vec![line(2, 2)]));
    let services = read(&connection, 1).services.unwrap();
    assert_eq!(services.len(), 1);
    let service = &services[0];
    assert_eq!(
      (
        service.service.id,
        service.quantity,
        service.newest_version_id
      ),
      (2, 2, Some(2))
    );
    let parts: Vec<(PartKind, i64, i64, i64, f64)> = service
      .parts
      .iter()
      .map(|part| {
        (
          part.kind,
          part.id,
          part.quantity,
          part.total_quantity,
          part.unit_cost,
        )
      })
      .collect();
    assert_eq!(
      parts,
      vec![
        (PartKind::Labour, 1, 1, 2, 30.0),
        (PartKind::Item, 1, 3, 6, 4.0),
        (PartKind::Assembly, 1, 1, 2, 8.0),
      ]
    );
  }

  #[test]
  fn service_line_takes_items_and_kits_part_by_part() {
    let connection = with_service();
    save_services(&connection, Some(vec![line(2, 2)]));
    // 2 services: 6 × item 1 and 2 kits; labour takes nothing.
    assert!(
      change_status(&connection, 1, STATUS_IN_PROGRESS)
        .unwrap()
        .is_empty()
    );
    assert_eq!(all_stock(&connection), (4, 1, 0));
    assert_eq!(orders_holding_assembly(&connection, 1).unwrap(), 1);

    // Return gives back exactly what it took.
    change_status(&connection, 1, STATUS_WAITING).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));
    assert_eq!(orders_holding_assembly(&connection, 1).unwrap(), 0);
  }

  #[test]
  fn service_line_adds_to_item_line_of_same_item_and_warns_when_short() {
    let connection = with_service();
    let input = CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![line(1, 2)],
      labours: vec![],
      assemblies: vec![],
      services: Some(vec![line(2, 3)]),
    };
    update(&connection, &input).unwrap();
    // 2 + 3 × 3 = 11 × item 1 (10 in stock), 3 kits (2 in stock).
    let warnings = change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    assert_eq!(all_stock(&connection), (-1, 1, -1));
    assert_eq!(
      warnings,
      vec![
        "B item: -1 in stock".to_string(),
        "Assembly: -1 in stock".to_string()
      ]
    );
  }

  #[test]
  fn quantity_edit_of_service_line_moves_only_the_difference() {
    let connection = with_service();
    save_services(&connection, Some(vec![line(2, 1)]));
    change_status(&connection, 1, STATUS_IN_PROGRESS).unwrap();
    assert_eq!(all_stock(&connection), (7, 1, 1));
    save_services(&connection, Some(vec![line(2, 2)]));
    assert_eq!(all_stock(&connection), (4, 1, 0));
    // Line left out of input: kept, no stock moves.
    save_services(&connection, None);
    assert_eq!(all_stock(&connection), (4, 1, 0));
    assert_eq!(read(&connection, 1).services.unwrap()[0].quantity, 2);
    // Empty list: line removed, stock back.
    save_services(&connection, Some(vec![]));
    assert_eq!(all_stock(&connection), (10, 1, 2));
    // Delete of an "En cours" order gives back its service parts.
    save_services(&connection, Some(vec![line(2, 1)]));
    delete(&connection, 1).unwrap();
    assert_eq!(all_stock(&connection), (10, 1, 2));
  }

  #[test]
  fn service_line_needs_a_version() {
    let connection = with_service();
    let input = |id| CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![],
      labours: vec![],
      assemblies: vec![],
      services: Some(vec![line(id, 1)]),
    };
    // Working copy 1 and unknown 9 are refused.
    assert!(update(&connection, &input(1)).is_err());
    assert!(update(&connection, &input(9)).is_err());
    // Same version twice, or quantity 0, is refused.
    let mut twice = input(2);
    twice.services = Some(vec![line(2, 1), line(2, 2)]);
    assert!(validate_lines(&twice).is_err());
    let mut zero = input(2);
    zero.services = Some(vec![line(2, 0)]);
    assert!(validate_lines(&zero).is_err());
  }

  #[test]
  fn check_service_line_stock_checks_each_part() {
    let connection = with_service();
    // 4 services: 12 × item 1 (10 in stock), 4 kits (2 in stock).
    let checks = check_service_stock(&connection, 2, 4).unwrap();
    let rows: Vec<(StockKind, i64, i64, i64, i64)> = checks
      .iter()
      .map(|part| {
        (
          part.kind,
          part.id,
          part.quantity,
          part.check.stock,
          part.check.missing,
        )
      })
      .collect();
    assert_eq!(
      rows,
      vec![
        (StockKind::Item, 1, 12, 10, 2),
        (StockKind::Assembly, 1, 4, 2, 2),
      ]
    );
    // Missing kits: build 2, which needs 4 × item 1.
    assert_eq!(checks[1].check.build, 2);
    // Enough stock: nothing missing.
    assert!(
      check_service_stock(&connection, 2, 1)
        .unwrap()
        .iter()
        .all(|part| part.check.missing == 0)
    );
    // Not a version; bad quantity.
    assert!(check_service_stock(&connection, 1, 1).is_err());
    assert!(check_service_stock(&connection, 2, 0).is_err());
  }

  fn item_price(connection: &Connection, item_id: i64) -> LinePrice {
    read(connection, 1)
      .items
      .into_iter()
      .find(|line| line.item.id == item_id)
      .unwrap()
      .price
  }

  #[test]
  fn new_line_freezes_current_price_and_keeps_it() {
    let connection = seeded();
    connection
      .execute("UPDATE item SET price = 50.0, cost = 20.0 WHERE id = 2", ())
      .unwrap();
    save(&connection, vec![line(2, 1)], vec![]);
    let frozen = item_price(&connection, 2);
    assert_eq!(
      (frozen.unit_price, frozen.unit_cost, frozen.price_changed),
      (50.0, 20.0, false)
    );

    connection
      .execute("UPDATE item SET price = 60.0, cost = 25.0 WHERE id = 2", ())
      .unwrap();
    save(&connection, vec![line(2, 3)], vec![]);
    assert_eq!(item_price(&connection, 2), frozen);
  }

  #[test]
  fn hand_price_replaces_frozen_price_and_marks_line_changed() {
    let connection = seeded();
    connection
      .execute("UPDATE item SET price = 50.0, cost = 20.0 WHERE id = 2", ())
      .unwrap();
    let priced = |unit_price| ServiceOrderLineInput {
      id: 2,
      quantity: 1,
      unit_price: Some(unit_price),
    };

    // Same as frozen price: no change.
    save(&connection, vec![priced(50.0)], vec![]);
    assert!(!item_price(&connection, 2).price_changed);

    save(&connection, vec![priced(45.0)], vec![]);
    let changed = item_price(&connection, 2);
    assert_eq!(
      (changed.unit_price, changed.unit_cost, changed.price_changed),
      (45.0, 20.0, true)
    );
    // Left out: line keeps its hand price.
    save(&connection, vec![line(2, 1)], vec![]);
    assert_eq!(item_price(&connection, 2), changed);
  }

  #[test]
  fn hand_price_must_be_0_or_more_and_is_rounded_to_cents() {
    let connection = seeded();
    let input = |unit_price| CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![ServiceOrderLineInput {
        id: 2,
        quantity: 1,
        unit_price: Some(unit_price),
      }],
      labours: vec![],
      assemblies: vec![],
      services: None,
    };
    for bad in [-0.01, f64::NAN, f64::INFINITY] {
      let error = update(&connection, &input(bad)).unwrap_err().to_string();
      assert!(error.contains("must be 0 or more"), "{error}");
    }
    update(&connection, &input(12.346)).unwrap();
    assert_eq!(item_price(&connection, 2).unit_price, 12.35);
    update(&connection, &input(0.0)).unwrap();
    assert_eq!(item_price(&connection, 2).unit_price, 0.0);
  }

  #[test]
  fn hand_change_clears_estimated() {
    let connection = seeded();
    connection
      .execute(
        "UPDATE junc_service_order_item SET unit_price = 5.0, price_estimated = 1",
        (),
      )
      .unwrap();
    let priced = |unit_price| ServiceOrderLineInput {
      id: 1,
      quantity: 2,
      unit_price: Some(unit_price),
    };
    // Same price: still estimated.
    save(&connection, vec![priced(5.0)], vec![]);
    let same = item_price(&connection, 1);
    assert_eq!((same.price_changed, same.price_estimated), (false, true));

    save(&connection, vec![priced(7.0)], vec![]);
    let changed = item_price(&connection, 1);
    assert_eq!(
      (
        changed.unit_price,
        changed.price_changed,
        changed.price_estimated
      ),
      (7.0, true, false)
    );
  }

  #[test]
  fn service_line_freezes_version_price_and_cost_of_parts() {
    let connection = with_service();
    // Assembly 1 has no cost: 2 × item 1 at 4.0.
    connection
      .execute_batch(
        "UPDATE item SET cost = 4.0 WHERE id = 1;
         UPDATE labour SET cost = 30.0 WHERE id = 1;",
      )
      .unwrap();
    save_services(&connection, Some(vec![line(2, 2)]));
    let price = read(&connection, 1).services.unwrap()[0].price;
    // 30 × 1 + 4 × 3 + 8 × 1 for one service.
    assert_eq!(
      (
        price.unit_price,
        price.unit_cost,
        price.discount_amount,
        price.discount_percent
      ),
      (150.0, 50.0, None, None)
    );
  }

  // ---- Reset prices (SS-266) ----

  #[test]
  fn reset_gives_current_prices_and_clears_flags() {
    let connection = seeded();
    connection
      .execute_batch(
        "UPDATE item SET price = 50.0, cost = 20.0 WHERE id = 1;
         UPDATE labour SET price = 70.0, cost = 30.0 WHERE id = 1;
         UPDATE junc_service_order_item SET unit_price = 5.0, price_estimated = 1;
         UPDATE junc_service_order_labour SET price_changed = 1;",
      )
      .unwrap();
    reset_prices(&connection, 1).unwrap();

    let order = read(&connection, 1);
    let item = &order.items[0];
    assert_eq!(item.quantity, 2);
    assert_eq!(
      (
        item.price.unit_price,
        item.price.unit_cost,
        item.price.price_changed,
        item.price.price_estimated
      ),
      (50.0, 20.0, false, false)
    );
    let labour = order.labours[0].price;
    assert_eq!(
      (labour.unit_price, labour.unit_cost, labour.price_changed),
      (70.0, 30.0, false)
    );
    assert_eq!(
      order.assemblies[0].price,
      current_price(&connection, "assembly", 1).unwrap()
    );
    // "En attente" holds no stock: nothing moves.
    assert_eq!(all_stock(&connection), (10, 1, 2));
  }

  #[test]
  fn reset_is_refused_unless_en_attente() {
    let connection = seeded();
    for status in [STATUS_IN_PROGRESS, STATUS_ARCHIVED, STATUS_FINISHED] {
      change_status(&connection, 1, status).unwrap();
      let error = reset_prices(&connection, 1).unwrap_err().to_string();
      assert!(error.contains("En attente"), "{error}");
    }
    assert!(reset_prices(&connection, 9).is_err());
  }

  #[test]
  fn reset_replaces_hand_price() {
    let connection = seeded();
    connection
      .execute("UPDATE item SET price = 50.0, cost = 20.0 WHERE id = 2", ())
      .unwrap();
    let priced = ServiceOrderLineInput {
      id: 2,
      quantity: 4,
      unit_price: Some(45.0),
    };
    save(&connection, vec![priced], vec![]);
    assert!(item_price(&connection, 2).price_changed);

    reset_prices(&connection, 1).unwrap();
    let price = item_price(&connection, 2);
    assert_eq!(
      (price.unit_price, price.unit_cost, price.price_changed),
      (50.0, 20.0, false)
    );
    assert_eq!(read(&connection, 1).items[0].quantity, 4);
  }

  /// Publishes version 3 of service 1: 2 × labour 1, price 200.
  fn add_version_3(connection: &Connection) {
    connection
      .execute_batch(
        "INSERT INTO service (id, name, status_id, price, version_of, version_number)
           VALUES (3, 'Brake job', 4, 200.0, 1, 2);
         INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price)
           VALUES (3, 1, 2, 80.0);",
      )
      .unwrap();
  }

  /// A saved line keeps its old version; a new line must be newest version.
  #[test]
  fn new_service_line_must_be_newest_version() {
    let connection = with_service();
    save_services(&connection, Some(vec![line(2, 1)]));
    add_version_3(&connection);
    let input = |services| CompleteServiceOrderInput {
      service_order: read(&connection, 1).service_order,
      items: vec![],
      labours: vec![],
      assemblies: vec![],
      services: Some(services),
    };

    // Saved line on version 2 stays.
    update(&connection, &input(vec![line(2, 3)])).unwrap();
    assert_eq!(read(&connection, 1).services.unwrap()[0].service.id, 2);

    // Removed, then added again: refused.
    update(&connection, &input(vec![])).unwrap();
    let error = update(&connection, &input(vec![line(2, 1)]))
      .unwrap_err()
      .to_string();
    assert!(error.contains("newest published version"), "{error}");
    update(&connection, &input(vec![line(3, 1)])).unwrap();

    // Service no longer published: no newest version, refused.
    update(&connection, &input(vec![])).unwrap();
    connection
      .execute("UPDATE service SET status_id = 3 WHERE id = 1", ())
      .unwrap();
    assert!(update(&connection, &input(vec![line(3, 1)])).is_err());
  }

  /// Line on version 2 moves to newest version 3, where a line already is:
  /// one line remains, with both quantities.
  #[test]
  fn reset_moves_service_line_to_newest_version() {
    let connection = with_service();
    save_services(&connection, Some(vec![line(2, 2)]));
    add_version_3(&connection);
    save_services(&connection, Some(vec![line(2, 2), line(3, 1)]));
    connection
      .execute(
        "UPDATE junc_service_order_service SET unit_price = 1.0, price_changed = 1",
        (),
      )
      .unwrap();

    reset_prices(&connection, 1).unwrap();
    let services = read(&connection, 1).services.unwrap();
    assert_eq!(services.len(), 1);
    let service = &services[0];
    assert_eq!((service.service.id, service.quantity), (3, 3));
    assert_eq!(service.price, version_price(&connection, 3).unwrap());
    assert_eq!(
      (service.price.unit_price, service.price.price_changed),
      (200.0, false)
    );
    assert_eq!(all_stock(&connection), (10, 1, 2));
  }

  /// Service no longer published: line stays on its version, at its price.
  #[test]
  fn reset_keeps_version_of_unpublished_service() {
    let connection = with_service();
    save_services(&connection, Some(vec![line(2, 2)]));
    connection
      .execute_batch(
        "UPDATE junc_service_order_service SET unit_price = 1.0, price_changed = 1;
         UPDATE service SET status_id = 3 WHERE id = 1;",
      )
      .unwrap();

    reset_prices(&connection, 1).unwrap();
    let service = &read(&connection, 1).services.unwrap()[0];
    assert_eq!((service.service.id, service.quantity), (2, 2));
    assert_eq!(
      (service.price.unit_price, service.price.price_changed),
      (150.0, false)
    );
  }
}
