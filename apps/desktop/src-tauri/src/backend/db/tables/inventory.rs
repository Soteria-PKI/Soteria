//! Rules shared by the 4 inventory types: item, box, labour and assembly.
//! Ids repeat across their 4 tables, so a record is a type and an id.

use super::archive::refuse_archived;
use super::complete_assembly::{self, CompleteAssemblyInput};
use super::complete_service::{in_transaction, open, sql};
use super::complete_service_order::orders_holding_assembly;
use super::crud_tables::{Item, ItemBox, Labour};
use super::vendor_links::{self, VendorLinkOwner};
use crate::backend::db::service_migration::STATUS_VERSION;
use rusqlite::{Connection, OptionalExtension};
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
  /// Service orders "En cours" with a line of this assembly: while there are
  /// any, its item lines cannot change. Part of `service_orders`.
  orders_holding_stock: i64,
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
    // An order counts once, with a line of this record or a service line
    // whose version has it as a part.
    usage.service_orders = count(&format!(
      "SELECT COUNT(*) FROM service_order AS so
       WHERE EXISTS (SELECT 1 FROM junc_service_order_{table} AS line
                     WHERE line.service_order_id = so.id AND line.{table}_id = ?1)
          OR EXISTS (SELECT 1 FROM junc_service_order_service AS line
                       JOIN junc_service_{table} AS part ON part.service_id = line.service_id
                     WHERE line.service_order_id = so.id AND part.{table}_id = ?1)"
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
  if kind == InventoryType::Assembly {
    usage.orders_holding_stock = orders_holding_assembly(connection, id)?;
  }
  usage.sales = count(&format!("SELECT COUNT(*) FROM sale WHERE {table}_id = ?1"))?;
  Ok(usage)
}

impl InventoryUsage {
  /// Sum of all counts: 0 when nothing uses the record.
  pub(crate) fn total(&self) -> i64 {
    self.services
      + self.service_versions
      + self.service_orders
      + self.purchase_orders
      + self.boxes
      + self.assemblies
      + self.sales
  }
}

/// A record in its new type, with the values of the edit form: shared fields
/// (name, SKU, price, cost, discount, tax class, stock, threshold) and
/// fields of the new type. `id` is ignored. An assembly has no vendor, and its
/// cost is calculated from its lines (`complete_assembly`). Vendor links are
/// not part of a record: `change_type` moves them.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum NewInventoryRecord {
  Item(Item),
  #[serde(rename = "box")]
  ItemBox(ItemBox),
  Assembly(CompleteAssemblyInput),
}

/// Type and id of a record.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InventoryKey {
  kind: InventoryType,
  id: i64,
}

/// Moves item, box or assembly `id` of type `kind` to the type of `record`,
/// in one transaction: inserts `record` as a new row (new id in its table),
/// moves tag links and vendor links (dropped for an assembly), then deletes
/// the old row with its box contents or assembly lines. Refused for labour,
/// for a record that something uses, and for a record with stock (empty stock
/// counts as 0). Returns the new type and id.
#[tauri::command]
pub(crate) fn change_inventory_type(
  kind: InventoryType,
  id: i64,
  record: NewInventoryRecord,
) -> Result<InventoryKey, String> {
  in_transaction(|connection| change_type(connection, kind, id, record))
}

pub(crate) fn change_type(
  connection: &Connection,
  kind: InventoryType,
  id: i64,
  record: NewInventoryRecord,
) -> Result<InventoryKey, String> {
  let to = match &record {
    NewInventoryRecord::Item(_) => InventoryType::Item,
    NewInventoryRecord::ItemBox(_) => InventoryType::ItemBox,
    NewInventoryRecord::Assembly(_) => InventoryType::Assembly,
  };
  if kind == InventoryType::Labour {
    return Err("Labour cannot change type".into());
  }
  if kind == to {
    return Err("The record already has this type".into());
  }
  let table = kind.table();
  let stock: i64 = sql(
    connection
      .query_row(
        &format!("SELECT COALESCE(quantity, 0) FROM {table} WHERE id = ?1"),
        (id,),
        |row| row.get(0),
      )
      .optional(),
  )?
  .ok_or_else(|| format!("{table} {id} not found"))?;
  refuse_archived(connection, table, id)?;
  if sql(usage(connection, kind, id))?.total() > 0 {
    return Err("This record is in use, so its type cannot change".into());
  }
  // Stock of one type never becomes stock of another (items are not kits).
  if stock != 0 {
    return Err(STOCK_NOT_ZERO.into());
  }

  // Old item is deleted below, so new record cannot hold it.
  let holds_old_item = kind == InventoryType::Item
    && match &record {
      NewInventoryRecord::ItemBox(item_box) => item_box.contained_item_id == Some(id),
      NewInventoryRecord::Assembly(input) => input.items.iter().any(|line| line.item_id == id),
      NewInventoryRecord::Item(_) => false,
    };
  if holds_old_item {
    return Err("The new record cannot contain the item that it replaces".into());
  }

  let new_id = match record {
    NewInventoryRecord::Item(mut item) => {
      check_name_and_sku("item", &item.name, &item.sku)?;
      check_sku_free(connection, &item.sku, Some((kind, id)))?;
      item.sku = trimmed(item.sku);
      sql(item.insert(connection))?
    }
    NewInventoryRecord::ItemBox(mut item_box) => {
      check_box(&item_box)?;
      refuse_archived_box_item(connection, &item_box, None)?;
      check_sku_free(connection, &item_box.sku, Some((kind, id)))?;
      item_box.sku = trimmed(item_box.sku);
      sql(item_box.insert(connection))?
    }
    NewInventoryRecord::Assembly(input) => {
      complete_assembly::create(connection, input, Some((kind, id)))?
    }
  };

  let new_table = to.table();
  sql(connection.execute(
    &format!(
      "INSERT OR IGNORE INTO junc_{new_table}_tag (tag_id, {new_table}_id)
         SELECT tag_id, ?1 FROM junc_{table}_tag WHERE {table}_id = ?2"
    ),
    (new_id, id),
  ))?;
  sql(connection.execute(
    &format!("DELETE FROM junc_{table}_tag WHERE {table}_id = ?1"),
    (id,),
  ))?;
  if let Some(old_links) = vendor_links(kind) {
    if let Some(new_links) = vendor_links(to) {
      sql(connection.execute(
        &format!(
          "INSERT INTO {new_links} ({new_table}_id, vendor_id, cost, vendor_sku, preferred)
             SELECT ?1, vendor_id, cost, vendor_sku, preferred FROM {old_links} WHERE {table}_id = ?2"
        ),
        (new_id, id),
      ))?;
    }
    sql(connection.execute(
      &format!("DELETE FROM {old_links} WHERE {table}_id = ?1"),
      (id,),
    ))?;
  }
  if kind == InventoryType::Assembly {
    sql(connection.execute(
      "DELETE FROM junc_assembly_item WHERE assembly_id = ?1",
      (id,),
    ))?;
  }
  sql(connection.execute(&format!("DELETE FROM {table} WHERE id = ?1"), (id,)))?;
  Ok(InventoryKey {
    kind: to,
    id: new_id,
  })
}

/// Vendor link table of a type (SS-259). Labour and assemblies have none.
pub(crate) fn vendor_links(kind: InventoryType) -> Option<&'static str> {
  match kind {
    InventoryType::Item => Some("junc_item_vendor"),
    InventoryType::ItemBox => Some("junc_item_box_vendor"),
    InventoryType::Labour | InventoryType::Assembly => None,
  }
}

/// Error of a type change of a record with stock.
pub(crate) const STOCK_NOT_ZERO: &str = "Set the stock to 0 before you change the type.";

/// Rules of an item: a name and a SKU.
fn check_name_and_sku(label: &str, name: &str, sku: &Option<String>) -> Result<(), String> {
  if name.trim().is_empty() {
    return Err(format!("The {label} needs a name"));
  }
  if sku.as_deref().is_none_or(|sku| sku.trim().is_empty()) {
    return Err(format!("The {label} needs a SKU"));
  }
  Ok(())
}

/// Rules of a box: a name, a SKU, an item inside, and 1 or more items per box.
fn check_box(item_box: &ItemBox) -> Result<(), String> {
  check_name_and_sku("box", &item_box.name, &item_box.sku)?;
  if item_box.contained_item_id.is_none() {
    return Err("The box needs an item inside".into());
  }
  if item_box
    .contained_quantity
    .is_none_or(|quantity| quantity < 1)
  {
    return Err("Items per box must be 1 or more".into());
  }
  Ok(())
}

/// Error of a new assembly line or new box contents with archived item
/// `name` (SS-264).
pub(crate) fn archived_item(name: &str) -> String {
  format!("{name} is archived.")
}

/// Refuses an archived item inside `item_box` when it is new: a new box
/// (`stored_id` is `None`), or another item than stored box `stored_id`
/// holds. A box keeps its archived item (SS-264).
pub(crate) fn refuse_archived_box_item(
  connection: &Connection,
  item_box: &ItemBox,
  stored_id: Option<i64>,
) -> Result<(), String> {
  let archived: Option<String> = sql(
    connection
      .query_row(
        "SELECT name FROM item WHERE id = ?1 AND archived = 1
           AND id IS NOT (SELECT contained_item_id FROM item_box WHERE id = ?2)",
        (item_box.contained_item_id, stored_id),
        |row| row.get(0),
      )
      .optional(),
  )?;
  match archived {
    Some(name) => Err(archived_item(&name)),
    None => Ok(()),
  }
}

/// Creates a box, as generic `create_item_box` does, but refused when its item inside
/// is archived (SS-264).
#[tauri::command]
pub(crate) fn create_box(item_box: ItemBox) -> Result<(), String> {
  in_transaction(|connection| insert_box(connection, &item_box).map(|_| ()))
}

/// Saves a box, as generic `update_item_box` does: refused while it is archived,
/// and when it gets an archived item inside (SS-264).
#[tauri::command]
pub(crate) fn update_box(item_box: ItemBox) -> Result<(), String> {
  in_transaction(|connection| save_box(connection, &item_box))
}

pub(crate) fn insert_box(connection: &Connection, item_box: &ItemBox) -> Result<i64, String> {
  refuse_archived_box_item(connection, item_box, None)?;
  sql(item_box.insert(connection))
}

pub(crate) fn save_box(connection: &Connection, item_box: &ItemBox) -> Result<(), String> {
  refuse_archived_box_item(connection, item_box, Some(item_box.id))?;
  item_box.update_active(connection)?;
  Ok(())
}

fn trimmed(sku: Option<String>) -> Option<String> {
  sku.map(|sku| sku.trim().to_string())
}

/// Error of a SKU that another record has.
pub(crate) const SKU_IN_USE: &str = "This SKU is already in use.";

/// Whether an item, box, labour or assembly other than record
/// `except_id` of type `except_type` has SKU `sku`. Case and white space at
/// ends do not count (see [`sku_key`]). An empty SKU, and SKU that record
/// `except_id` has now, are never in use. Forms call this before a generic
/// save.
#[tauri::command]
pub(crate) fn sku_in_use(
  sku: String,
  except_type: Option<InventoryType>,
  except_id: Option<i64>,
) -> Result<bool, String> {
  let except = except_type.zip(except_id);
  sql(sku_taken(&open()?, &sku, except))
}

/// Id of record of type `kind` with SKU `sku`, compared as [`sku_taken`]
/// does; highest id when several have it. Create screen reads id of a new
/// record with it, since generic creates return no id.
#[tauri::command]
pub(crate) fn inventory_id_by_sku(kind: InventoryType, sku: String) -> Result<Option<i64>, String> {
  sql(id_by_sku(&open()?, kind, &sku))
}

pub(crate) fn id_by_sku(
  connection: &Connection,
  kind: InventoryType,
  sku: &str,
) -> rusqlite::Result<Option<i64>> {
  let key = sku_key(sku);
  if key.is_empty() {
    return Ok(None);
  }
  Ok(ids_with_sku(connection, kind, &key)?.into_iter().max())
}

/// SKU as compared: Unicode lowercase, without white space at ends. SQL
/// `lower` and `trim` change only ASCII letters and spaces, so Rust compares.
pub(crate) fn sku_key(sku: &str) -> String {
  sku.trim().to_lowercase()
}

/// Ids of records of type `kind` whose SKU gives `key` (see [`sku_key`]).
fn ids_with_sku(
  connection: &Connection,
  kind: InventoryType,
  key: &str,
) -> rusqlite::Result<Vec<i64>> {
  let mut statement = connection.prepare(&format!(
    "SELECT id, sku FROM {} WHERE sku IS NOT NULL",
    kind.table()
  ))?;
  let rows = statement.query_map((), |row| {
    Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
  })?;
  let mut ids = Vec::new();
  for row in rows {
    let (id, sku) = row?;
    if sku_key(&sku) == key {
      ids.push(id);
    }
  }
  Ok(ids)
}

pub(crate) fn sku_taken(
  connection: &Connection,
  sku: &str,
  except: Option<(InventoryType, i64)>,
) -> rusqlite::Result<bool> {
  let key = sku_key(sku);
  if key.is_empty() {
    return Ok(false);
  }
  // A duplicate that exists already must not block a save of other fields.
  if let Some((kind, id)) = except {
    let stored: Option<String> = connection
      .query_row(
        &format!("SELECT sku FROM {} WHERE id = ?1", kind.table()),
        (id,),
        |row| row.get(0),
      )
      .optional()?
      .flatten();
    if stored.is_some_and(|stored| sku_key(&stored) == key) {
      return Ok(false);
    }
  }
  for kind in [
    InventoryType::Item,
    InventoryType::ItemBox,
    InventoryType::Labour,
    InventoryType::Assembly,
  ] {
    let except_id = except
      .filter(|(except_kind, _)| *except_kind == kind)
      .map(|(_, id)| id);
    let ids = ids_with_sku(connection, kind, &key)?;
    if ids.iter().any(|id| Some(*id) != except_id) {
      return Ok(true);
    }
  }
  Ok(false)
}

/// Refuses `sku` when another record has it (see [`sku_taken`]).
pub(crate) fn check_sku_free(
  connection: &Connection,
  sku: &Option<String>,
  except: Option<(InventoryType, i64)>,
) -> Result<(), String> {
  if sql(sku_taken(connection, sku.as_deref().unwrap_or(""), except))? {
    return Err(SKU_IN_USE.into());
  }
  Ok(())
}

/// New record of "New item…" on a service order or a purchase order
/// (SS-265): `{ item: … }`, `{ box: … }` or `{ labour: … }`. No assemblies.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum OrderRecord {
  Item(Item),
  #[serde(rename = "box")]
  ItemBox(ItemBox),
  Labour(Labour),
}

/// Vendor of a purchase order and cost of one unit (or one box) from it.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrderVendorLink {
  vendor_id: i64,
  cost: Option<f64>,
}

/// Creates `record` in one transaction, with a link to vendor of
/// `vendor_link` for an item or a box (preferred when it is first link).
/// Same rules as inventory forms: name, SKU that no other record has (see
/// [`sku_taken`]), price and cost 0 or more; a box needs an item inside and
/// 1 or more items per box, labour a duration of 1 minute or more. A new item
/// or box starts with 0 in stock. Returns new id.
#[tauri::command]
pub(crate) fn create_inventory_for_order(
  record: OrderRecord,
  vendor_link: Option<OrderVendorLink>,
) -> Result<i64, String> {
  in_transaction(|connection| create_for_order(connection, record, vendor_link))
}

pub(crate) fn create_for_order(
  connection: &Connection,
  record: OrderRecord,
  vendor_link: Option<OrderVendorLink>,
) -> Result<i64, String> {
  if matches!(record, OrderRecord::Labour(_)) && vendor_link.is_some() {
    return Err("Labour has no vendor".into());
  }
  let (owner, id) = match record {
    OrderRecord::Item(mut item) => {
      check_name_and_sku("item", &item.name, &item.sku)?;
      check_money(item.price, item.cost)?;
      check_sku_free(connection, &item.sku, None)?;
      item.name = item.name.trim().to_string();
      item.sku = trimmed(item.sku);
      item.quantity = Some(0);
      let id = sql(item.insert(connection))?;
      (Some(VendorLinkOwner::Item(id)), id)
    }
    OrderRecord::ItemBox(mut item_box) => {
      check_box(&item_box)?;
      check_money(item_box.price, item_box.cost)?;
      check_sku_free(connection, &item_box.sku, None)?;
      item_box.name = item_box.name.trim().to_string();
      item_box.sku = trimmed(item_box.sku);
      item_box.quantity = Some(0);
      let id = insert_box(connection, &item_box)?;
      (Some(VendorLinkOwner::ItemBox(id)), id)
    }
    OrderRecord::Labour(mut labour) => {
      check_name_and_sku("labour", &labour.name, &labour.sku)?;
      check_money(labour.price, labour.cost)?;
      if labour.duration.is_none_or(|minutes| minutes < 1) {
        return Err("The duration must be 1 minute or more".into());
      }
      check_sku_free(connection, &labour.sku, None)?;
      labour.name = labour.name.trim().to_string();
      labour.sku = trimmed(labour.sku);
      (None, sql(labour.insert(connection))?)
    }
  };
  if let (Some(owner), Some(link)) = (owner, vendor_link) {
    vendor_links::add_link(connection, owner, link.vendor_id, link.cost)?;
  }
  Ok(id)
}

/// Rules of price and cost: empty, or 0 or more.
fn check_money(price: Option<f64>, cost: Option<f64>) -> Result<(), String> {
  let bad = |value: Option<f64>| value.is_some_and(|value| value.is_nan() || value < 0.0);
  if bad(price) {
    return Err("The price must be 0 or more".into());
  }
  if bad(cost) {
    return Err("The cost must be 0 or more".into());
  }
  Ok(())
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
  fn counts_service_orders_with_record_as_part_of_service_line() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO junc_service_item (service_id, item_id, quantity) VALUES (3, 1, 2);
       INSERT INTO junc_service_labour (service_id, labour_id, quantity) VALUES (3, 1, 1);
       INSERT INTO service_order (id, date_created) VALUES (3, '2026-01-03');
       INSERT INTO junc_service_order_service (service_order_id, service_id, quantity)
         VALUES (1, 3, 1), (2, 3, 1);
       INSERT INTO junc_service_order_item (service_order_id, item_id) VALUES (1, 1), (3, 1);",
    );
    // Order 1 has item 1 on a line and in its service: counted once.
    assert_eq!(usage(&connection, Item, 1).unwrap().service_orders, 3);
    assert_eq!(usage(&connection, Labour, 1).unwrap().service_orders, 2);
    assert_eq!(usage(&connection, Item, 2).unwrap().service_orders, 0);
    assert_eq!(usage(&connection, Assembly, 1).unwrap().service_orders, 0);
  }

  #[test]
  fn counts_orders_in_progress_that_hold_assembly_stock() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO service_order (id, date_created, status_id)
         VALUES (3, '2026-01-03', 2), (4, '2026-01-04', 3);
       INSERT INTO junc_service_order_assembly (service_order_id, assembly_id)
         VALUES (1, 1), (3, 1), (4, 1);",
    );
    let kit = usage(&connection, Assembly, 1).unwrap();
    // Waiting order 1 and finished order 4 move no stock any more.
    assert_eq!((kit.service_orders, kit.orders_holding_stock), (3, 1));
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
  fn finds_sku_across_types() {
    let connection = database();
    assert!(sku_taken(&connection, "L1", None).unwrap());
    assert!(sku_taken(&connection, " b1 ", None).unwrap());
    assert!(!sku_taken(&connection, "X1", None).unwrap());
    assert!(!sku_taken(&connection, "  ", None).unwrap());
    // Own SKU is free for the record itself only.
    assert!(!sku_taken(&connection, "A1", Some((Assembly, 1))).unwrap());
    assert!(sku_taken(&connection, "A1", Some((Item, 1))).unwrap());
    assert!(sku_taken(&connection, "I1", Some((Item, 2))).unwrap());
  }

  #[test]
  fn compares_sku_with_unicode_case_and_white_space() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO item (id, sku, name) VALUES (3, 'ÉCROU-1', 'Nut');
       INSERT INTO labour (id, sku, name) VALUES (2, 'Tab-1' || char(9), 'Tab');",
    );
    assert!(sku_taken(&connection, "écrou-1", None).unwrap());
    assert!(sku_taken(&connection, "\u{a0}Écrou-1 ", None).unwrap());
    assert!(sku_taken(&connection, "tab-1", None).unwrap());
    assert!(sku_taken(&connection, "TAB-1\t", Some((Item, 3))).unwrap());
    assert!(!sku_taken(&connection, "ecrou-1", None).unwrap());
    assert!(!sku_taken(&connection, "\t", None).unwrap());
  }

  #[test]
  fn finds_id_by_sku_of_one_type() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO item (id, sku, name)
         VALUES (5, ' écrou-1', 'Nut'), (4, 'ÉCROU-1' || char(9), 'Nut');",
    );
    // Highest id of several; other types do not count.
    assert_eq!(id_by_sku(&connection, Item, "Écrou-1").unwrap(), Some(5));
    assert_eq!(id_by_sku(&connection, Item, "i1 ").unwrap(), Some(1));
    assert_eq!(id_by_sku(&connection, ItemBox, "I1").unwrap(), None);
    assert_eq!(id_by_sku(&connection, Labour, "l1").unwrap(), Some(1));
    assert_eq!(id_by_sku(&connection, Assembly, " ").unwrap(), None);
  }

  #[test]
  fn unchanged_sku_is_free_even_with_old_duplicate() {
    let connection = database();
    run(
      &connection,
      "INSERT INTO item (id, sku, name) VALUES (3, 'I1', 'Pad copy');",
    );
    // Items 1 and 3 had same SKU before uniqueness: each can save it again.
    assert!(!sku_taken(&connection, "I1", Some((Item, 1))).unwrap());
    assert!(!sku_taken(&connection, " i1", Some((Item, 3))).unwrap());
    // A change to it, or a new record, is still refused.
    assert!(sku_taken(&connection, "I1", Some((Item, 2))).unwrap());
    assert!(sku_taken(&connection, "I1", Some((Labour, 1))).unwrap());
    assert!(sku_taken(&connection, "I1", None).unwrap());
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

#[cfg(test)]
mod type_change_tests {
  use super::*;
  use crate::backend::db::tables::complete_assembly::AssemblyLineInput;
  use crate::crud_tables::Assembly;
  use rusqlite::OptionalExtension;

  /// Item 1 (2 tags, unused), item 2 (in box 1 and assembly 1), box 1,
  /// assembly 1 (no manual price), labour 1.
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
        "INSERT INTO vendor (id, name) VALUES (1, 'Parts Inc');
         INSERT INTO discount (id, discount_type, amount) VALUES (1, 'percent', 10);
         INSERT INTO tax_class (id, class, amount) VALUES (1, 'GST', 5);
         INSERT INTO tag (id, name) VALUES (1, 'Brake'), (2, 'Kit');
         INSERT INTO item (id, sku, name, cost, price, quantity, discount_id, tax_class_id,
                           low_stock_at)
           VALUES (1, 'I1', 'Pad', 4.0, 10.0, 7, 1, 1, 2),
                  (2, 'I2', 'Clip', 1.0, 2.5, 50, NULL, NULL, NULL);
         INSERT INTO item_box (id, sku, name, cost, price, quantity, contained_item_id,
                               contained_quantity, discount_id, tax_class_id, low_stock_at)
           VALUES (1, 'B1', 'Clip box', 8.0, 20.0, 3, 2, 10, 1, 1, 1);
         INSERT INTO junc_item_vendor (item_id, vendor_id, cost, vendor_sku, preferred)
           VALUES (1, 1, 3.5, 'PI-1', 1);
         INSERT INTO junc_item_box_vendor (item_box_id, vendor_id, cost, vendor_sku, preferred)
           VALUES (1, 1, 7.0, NULL, 1);
         INSERT INTO assembly (id, sku, name, cost, price, discount_id, tax_class_id, quantity,
                               low_stock_at)
           VALUES (1, 'A1', 'Clip kit', 2.0, NULL, 1, 1, 5, 2);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (1, 2, 2);
         INSERT INTO labour (id, sku, name) VALUES (1, 'L1', 'Fit');
         INSERT INTO junc_item_tag (tag_id, item_id) VALUES (1, 1), (2, 1);
         INSERT INTO junc_item_box_tag (tag_id, item_box_id) VALUES (1, 1);
         INSERT INTO junc_assembly_tag (tag_id, assembly_id) VALUES (2, 1);",
      )
      .unwrap();
    connection
  }

  /// Runs a change in a transaction kept only on success, as the command.
  fn change(
    connection: &Connection,
    kind: InventoryType,
    id: i64,
    record: NewInventoryRecord,
  ) -> Result<InventoryKey, String> {
    let transaction = connection.unchecked_transaction().unwrap();
    let result = change_type(&transaction, kind, id, record);
    if result.is_ok() {
      transaction.commit().unwrap();
    }
    result
  }

  fn row<T>(
    connection: &Connection,
    table: &str,
    id: i64,
    map: fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
  ) -> Option<T> {
    connection
      .query_row(&format!("SELECT * FROM {table} WHERE id = ?1"), (id,), map)
      .optional()
      .unwrap()
  }

  fn count(connection: &Connection, query: &str) -> i64 {
    connection.query_row(query, (), |row| row.get(0)).unwrap()
  }

  /// Item 1 as a box that holds `contained` × item 2.
  fn pad_as_box(connection: &Connection, contained: Option<i64>) -> NewInventoryRecord {
    let old = row(connection, "item", 1, Item::from_row).unwrap();
    NewInventoryRecord::ItemBox(ItemBox {
      sku: old.sku,
      name: old.name,
      cost: old.cost,
      price: old.price,
      quantity: old.quantity,
      contained_item_id: Some(2),
      contained_quantity: contained,
      discount_id: old.discount_id,
      tax_class_id: old.tax_class_id,
      low_stock_at: old.low_stock_at,
      ..Default::default()
    })
  }

  /// Stock of one record set to 0, as a type change needs.
  fn no_stock(connection: &Connection, table: &str, id: i64) {
    connection
      .execute(
        &format!("UPDATE {table} SET quantity = 0 WHERE id = ?1"),
        (id,),
      )
      .unwrap();
  }

  #[test]
  fn item_to_box_keeps_shared_fields_and_tags() {
    let connection = database();
    no_stock(&connection, "item", 1);
    let key = change(
      &connection,
      InventoryType::Item,
      1,
      pad_as_box(&connection, Some(4)),
    )
    .unwrap();
    assert_eq!(key.kind, InventoryType::ItemBox);

    let pad = row(&connection, "item_box", key.id, ItemBox::from_row).unwrap();
    assert_eq!((pad.sku.as_deref(), pad.name.as_str()), (Some("I1"), "Pad"));
    assert_eq!(
      (pad.cost, pad.price, pad.quantity),
      (Some(4.0), Some(10.0), Some(0))
    );
    assert_eq!(
      (pad.discount_id, pad.tax_class_id, pad.low_stock_at),
      (Some(1), Some(1), Some(2))
    );
    assert_eq!(
      (pad.contained_item_id, pad.contained_quantity),
      (Some(2), Some(4))
    );

    assert!(row(&connection, "item", 1, Item::from_row).is_none());
    assert_eq!(
      count(
        &connection,
        &format!(
          "SELECT COUNT(*) FROM junc_item_box_tag WHERE item_box_id = {}",
          key.id
        )
      ),
      2
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM junc_item_tag WHERE item_id = 1"
      ),
      0
    );
    // Vendor link moves with its values.
    let link: (i64, i64, Option<f64>, Option<String>, bool) = connection
      .query_row(
        "SELECT item_box_id, vendor_id, cost, vendor_sku, preferred
         FROM junc_item_box_vendor WHERE item_box_id != 1",
        (),
        |row| {
          Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
          ))
        },
      )
      .unwrap();
    assert_eq!(link, (key.id, 1, Some(3.5), Some("PI-1".into()), true));
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM junc_item_vendor"),
      0
    );
  }

  #[test]
  fn box_to_assembly_drops_contents_and_vendor() {
    let connection = database();
    // Empty stock counts as 0.
    connection
      .execute("UPDATE item_box SET quantity = NULL WHERE id = 1", ())
      .unwrap();
    let old = row(&connection, "item_box", 1, ItemBox::from_row).unwrap();
    let record = NewInventoryRecord::Assembly(CompleteAssemblyInput {
      assembly: Assembly {
        sku: old.sku,
        name: old.name,
        price: old.price,
        discount_id: old.discount_id,
        tax_class_id: old.tax_class_id,
        quantity: old.quantity,
        low_stock_at: old.low_stock_at,
        ..Default::default()
      },
      items: vec![AssemblyLineInput {
        item_id: 1,
        quantity: 3,
      }],
    });
    let key = change(&connection, InventoryType::ItemBox, 1, record).unwrap();
    assert_eq!(key.kind, InventoryType::Assembly);

    let kit = complete_assembly::read(&connection, key.id)
      .unwrap()
      .unwrap();
    let json = serde_json::to_value(&kit).unwrap();
    assert_eq!(json["assembly"]["sku"], "B1");
    assert_eq!(json["assembly"]["name"], "Clip box");
    // Price stays as manual price; cost comes from lines (3 × 4).
    assert_eq!(json["assembly"]["price"], 20.0);
    assert_eq!(json["effectivePrice"], 20.0);
    assert_eq!(json["assembly"]["cost"], 12.0);
    assert_eq!(json["assembly"]["quantity"], serde_json::Value::Null);
    assert_eq!(json["assembly"]["lowStockAt"], 1);
    assert_eq!(json["assembly"]["discountId"], 1);
    assert_eq!(json["items"].as_array().unwrap().len(), 1);

    assert!(row(&connection, "item_box", 1, ItemBox::from_row).is_none());
    assert_eq!(
      count(
        &connection,
        &format!(
          "SELECT COUNT(*) FROM junc_assembly_tag WHERE assembly_id = {} AND tag_id = 1",
          key.id
        )
      ),
      1
    );
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM junc_item_box_tag"),
      0
    );
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM junc_item_box_vendor"),
      0
    );
  }

  #[test]
  fn box_to_assembly_refuses_line_quantity_above_max() {
    use crate::backend::db::tables::complete_assembly::MAX_QUANTITY;
    let connection = database();
    no_stock(&connection, "item_box", 1);
    let record = NewInventoryRecord::Assembly(CompleteAssemblyInput {
      assembly: Assembly {
        sku: Some("B1".into()),
        name: "Clip box".into(),
        ..Default::default()
      },
      items: vec![AssemblyLineInput {
        item_id: 1,
        quantity: MAX_QUANTITY + 1,
      }],
    });
    assert_eq!(
      change(&connection, InventoryType::ItemBox, 1, record).unwrap_err(),
      format!("The quantity of item 1 must be {MAX_QUANTITY} or less")
    );
    assert!(row(&connection, "item_box", 1, ItemBox::from_row).is_some());
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM assembly"), 1);
  }

  #[test]
  fn assembly_to_item_drops_lines() {
    let connection = database();
    no_stock(&connection, "assembly", 1);
    let old = row(&connection, "assembly", 1, Assembly::from_row).unwrap();
    let record = NewInventoryRecord::Item(Item {
      sku: old.sku,
      name: old.name,
      cost: old.cost,
      price: old.price,
      quantity: old.quantity,
      discount_id: old.discount_id,
      tax_class_id: old.tax_class_id,
      low_stock_at: old.low_stock_at,
      ..Default::default()
    });
    let key = change(&connection, InventoryType::Assembly, 1, record).unwrap();
    assert_eq!(key.kind, InventoryType::Item);

    let kit = row(&connection, "item", key.id, Item::from_row).unwrap();
    assert_eq!(
      (kit.sku.as_deref(), kit.name.as_str()),
      (Some("A1"), "Clip kit")
    );
    assert_eq!(
      (kit.cost, kit.price, kit.quantity),
      (Some(2.0), None, Some(0))
    );
    assert_eq!(
      (kit.discount_id, kit.tax_class_id, kit.low_stock_at),
      (Some(1), Some(1), Some(2))
    );

    assert!(row(&connection, "assembly", 1, Assembly::from_row).is_none());
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM junc_assembly_item"),
      0
    );
    assert_eq!(
      count(
        &connection,
        &format!(
          "SELECT COUNT(*) FROM junc_item_tag WHERE item_id = {} AND tag_id = 2",
          key.id
        )
      ),
      1
    );
  }

  /// Row counts of tables that a change writes, and item 1 as JSON.
  fn snapshot(connection: &Connection) -> (Vec<i64>, serde_json::Value) {
    let counts = [
      "item",
      "item_box",
      "assembly",
      "labour",
      "junc_assembly_item",
      "junc_item_tag",
      "junc_item_box_tag",
      "junc_assembly_tag",
    ]
    .iter()
    .map(|table| count(connection, &format!("SELECT COUNT(*) FROM {table}")))
    .collect();
    let pad = row(connection, "item", 1, Item::from_row);
    (counts, serde_json::to_value(pad).unwrap())
  }

  #[test]
  fn refusals_change_nothing() {
    let connection = database();
    no_stock(&connection, "item", 1);
    no_stock(&connection, "item_box", 1);
    let before = snapshot(&connection);
    let refused = |kind: InventoryType, id: i64, record: NewInventoryRecord| {
      let result = change(&connection, kind, id, record);
      assert!(result.is_err(), "{kind:?} {id}: {result:?}");
      assert_eq!(snapshot(&connection), before);
      result.unwrap_err()
    };
    let item = |sku: Option<&str>| {
      NewInventoryRecord::Item(Item {
        sku: sku.map(String::from),
        name: "Moved".into(),
        ..Default::default()
      })
    };

    assert!(refused(InventoryType::Labour, 1, item(Some("L1"))).contains("Labour"));
    // Item 2 is in box 1 and in assembly 1.
    let in_use = refused(InventoryType::Item, 2, pad_as_box(&connection, Some(1)));
    assert!(in_use.contains("in use"));
    // Rules of new type.
    refused(InventoryType::Item, 1, pad_as_box(&connection, None));
    refused(InventoryType::Item, 1, pad_as_box(&connection, Some(0)));
    refused(InventoryType::ItemBox, 1, item(None));
    refused(InventoryType::ItemBox, 1, item(Some("  ")));
    refused(
      InventoryType::Item,
      1,
      NewInventoryRecord::Assembly(CompleteAssemblyInput {
        assembly: Assembly {
          sku: Some("A9".into()),
          name: " ".into(),
          ..Default::default()
        },
        items: vec![],
      }),
    );
    let mut taken = pad_as_box(&connection, Some(1));
    if let NewInventoryRecord::ItemBox(item_box) = &mut taken {
      item_box.sku = Some("a1".into());
    }
    assert_eq!(refused(InventoryType::Item, 1, taken), SKU_IN_USE);
    // Same type, unknown record, and a box that holds the item it replaces.
    refused(InventoryType::Item, 1, item(Some("I1")));
    refused(InventoryType::Assembly, 9, item(Some("A9")));
    let mut holds_itself = pad_as_box(&connection, Some(1));
    if let NewInventoryRecord::ItemBox(item_box) = &mut holds_itself {
      item_box.contained_item_id = Some(1);
    }
    refused(InventoryType::Item, 1, holds_itself);
    // Unknown item inside: refused by foreign key after the insert.
    let mut unknown = pad_as_box(&connection, Some(1));
    if let NewInventoryRecord::ItemBox(item_box) = &mut unknown {
      item_box.contained_item_id = Some(99);
    }
    refused(InventoryType::Item, 1, unknown);
  }

  /// Item 1 (7), box 1 (3) and assembly 1 (5 kits) have stock.
  #[test]
  fn stock_refuses_type_change() {
    let connection = database();
    let before = snapshot(&connection);
    let item = || {
      NewInventoryRecord::Item(Item {
        sku: Some("NEW".into()),
        name: "Moved".into(),
        ..Default::default()
      })
    };
    let refused = |kind: InventoryType, id: i64, record: NewInventoryRecord| {
      assert_eq!(
        change(&connection, kind, id, record).unwrap_err(),
        STOCK_NOT_ZERO
      );
      assert_eq!(snapshot(&connection), before);
    };
    refused(InventoryType::Item, 1, pad_as_box(&connection, Some(1)));
    refused(InventoryType::ItemBox, 1, item());
    refused(InventoryType::Assembly, 1, item());

    // Stock below 0 also refuses.
    connection
      .execute("UPDATE item SET quantity = -2 WHERE id = 1", ())
      .unwrap();
    let before = snapshot(&connection);
    let below = change(
      &connection,
      InventoryType::Item,
      1,
      pad_as_box(&connection, Some(1)),
    );
    assert_eq!(below.unwrap_err(), STOCK_NOT_ZERO);
    assert_eq!(snapshot(&connection), before);

    no_stock(&connection, "assembly", 1);
    assert!(change(&connection, InventoryType::Assembly, 1, item()).is_ok());
  }

  /// Box 1 holds item 2 (Clip); item 1 (Pad) and item 2 are archived.
  #[test]
  fn box_refuses_new_archived_item_inside() {
    let connection = database();
    connection
      .execute("UPDATE item SET archived = 1", ())
      .unwrap();
    let mut clip_box = row(&connection, "item_box", 1, ItemBox::from_row).unwrap();

    // Box keeps its archived item.
    clip_box.name = "Clip box 2".into();
    save_box(&connection, &clip_box).unwrap();
    clip_box.contained_item_id = Some(1);
    assert_eq!(
      save_box(&connection, &clip_box).unwrap_err(),
      "Pad is archived."
    );
    let stored = row(&connection, "item_box", 1, ItemBox::from_row).unwrap();
    assert_eq!(
      (stored.name.as_str(), stored.contained_item_id),
      ("Clip box 2", Some(2))
    );

    clip_box.sku = Some("B2".into());
    assert_eq!(
      insert_box(&connection, &clip_box).unwrap_err(),
      "Pad is archived."
    );
    clip_box.contained_item_id = Some(2);
    assert_eq!(
      insert_box(&connection, &clip_box).unwrap_err(),
      "Clip is archived."
    );
    clip_box.contained_item_id = None;
    assert!(insert_box(&connection, &clip_box).is_ok());

    // A type change makes a new box.
    no_stock(&connection, "assembly", 1);
    let refused = change(
      &connection,
      InventoryType::Assembly,
      1,
      NewInventoryRecord::ItemBox(ItemBox {
        sku: Some("NEW".into()),
        name: "Moved".into(),
        contained_item_id: Some(2),
        contained_quantity: Some(1),
        ..Default::default()
      }),
    );
    assert_eq!(refused.unwrap_err(), "Clip is archived.");
  }
}

#[cfg(test)]
mod order_record_tests {
  use super::*;

  /// Vendors 1 and 2, item 1 (SKU "PAD-1"), labour 1 (SKU "FIT").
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
        "INSERT INTO vendor (id, name) VALUES (1, 'Parts Inc'), (2, 'Other');
         INSERT INTO item (id, sku, name) VALUES (1, 'PAD-1', 'Pad');
         INSERT INTO labour (id, sku, name, duration) VALUES (1, 'FIT', 'Fit', 30);",
      )
      .unwrap();
    connection
  }

  /// Runs a create in a transaction kept only on success, as command does.
  fn create(
    connection: &Connection,
    record: OrderRecord,
    vendor_link: Option<OrderVendorLink>,
  ) -> Result<i64, String> {
    let transaction = connection.unchecked_transaction().unwrap();
    let result = create_for_order(&transaction, record, vendor_link);
    if result.is_ok() {
      transaction.commit().unwrap();
    }
    result
  }

  fn item(sku: &str) -> OrderRecord {
    OrderRecord::Item(Item {
      sku: Some(sku.into()),
      name: " Wiper blade ".into(),
      cost: Some(6.5),
      price: Some(14.0),
      quantity: Some(9),
      ..Item::default()
    })
  }

  fn item_box(contained: Option<i64>, per_box: Option<i64>) -> OrderRecord {
    OrderRecord::ItemBox(ItemBox {
      sku: Some("PAD-BOX".into()),
      name: "Pad box".into(),
      cost: Some(40.0),
      contained_item_id: contained,
      contained_quantity: per_box,
      ..ItemBox::default()
    })
  }

  fn labour(duration: Option<i64>) -> OrderRecord {
    OrderRecord::Labour(Labour {
      sku: Some("ALIGN".into()),
      name: "Alignment".into(),
      price: Some(90.0),
      duration,
      ..Labour::default()
    })
  }

  fn link(vendor_id: i64, cost: f64) -> Option<OrderVendorLink> {
    Some(OrderVendorLink {
      vendor_id,
      cost: Some(cost),
    })
  }

  fn count(connection: &Connection, query: &str) -> i64 {
    connection.query_row(query, (), |row| row.get(0)).unwrap()
  }

  type Links = Vec<(i64, i64, Option<f64>, bool)>;

  fn links(connection: &Connection, table: &str, owner: &str) -> Links {
    let mut statement = connection
      .prepare(&format!(
        "SELECT {owner}_id, vendor_id, cost, preferred FROM {table} ORDER BY {owner}_id"
      ))
      .unwrap();
    statement
      .query_map((), |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
      })
      .unwrap()
      .collect::<Result<_, _>>()
      .unwrap()
  }

  #[test]
  fn creates_item_with_trimmed_fields_and_no_stock() {
    let connection = database();
    let id = create(&connection, item("  WB-18 "), None).unwrap();
    assert_eq!(id, 2);
    let row: (String, String, Option<f64>, Option<f64>, Option<i64>) = connection
      .query_row(
        "SELECT sku, name, cost, price, quantity FROM item WHERE id = ?1",
        (id,),
        |row| {
          Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
          ))
        },
      )
      .unwrap();
    assert_eq!(
      row,
      (
        "WB-18".into(),
        "Wiper blade".into(),
        Some(6.5),
        Some(14.0),
        Some(0)
      )
    );
    // No vendor link without a vendor (service order).
    assert!(links(&connection, "junc_item_vendor", "item").is_empty());
  }

  #[test]
  fn item_of_purchase_order_gets_preferred_vendor_link() {
    let connection = database();
    let id = create(&connection, item("WB-18"), link(1, 6.25)).unwrap();
    assert_eq!(
      links(&connection, "junc_item_vendor", "item"),
      vec![(id, 1, Some(6.25), true)]
    );
  }

  #[test]
  fn creates_box_with_vendor_link() {
    let connection = database();
    let id = create(&connection, item_box(Some(1), Some(10)), link(2, 40.0)).unwrap();
    let row: (Option<i64>, Option<i64>, Option<i64>) = connection
      .query_row(
        "SELECT contained_item_id, contained_quantity, quantity FROM item_box WHERE id = ?1",
        (id,),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
      )
      .unwrap();
    assert_eq!(row, (Some(1), Some(10), Some(0)));
    assert_eq!(
      links(&connection, "junc_item_box_vendor", "item_box"),
      vec![(id, 2, Some(40.0), true)]
    );
    assert!(links(&connection, "junc_item_vendor", "item").is_empty());
  }

  #[test]
  fn creates_labour() {
    let connection = database();
    let id = create(&connection, labour(Some(45)), None).unwrap();
    let duration: Option<i64> = connection
      .query_row("SELECT duration FROM labour WHERE id = ?1", (id,), |row| {
        row.get(0)
      })
      .unwrap();
    assert_eq!(duration, Some(45));
  }

  #[test]
  fn refuses_sku_of_any_record_in_any_case() {
    let connection = database();
    assert_eq!(
      create(&connection, item(" pad-1 "), link(1, 1.0)),
      Err(SKU_IN_USE.into())
    );
    // SKU of labour blocks an item too.
    assert_eq!(
      create(&connection, item("fit"), None),
      Err(SKU_IN_USE.into())
    );
  }

  #[test]
  fn box_with_archived_item_inside_is_refused() {
    let connection = database();
    connection
      .execute("UPDATE item SET archived = 1 WHERE id = 1", ())
      .unwrap();
    assert_eq!(
      create(&connection, item_box(Some(1), Some(10)), link(1, 40.0)).unwrap_err(),
      "Pad is archived."
    );
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM item_box"), 0);
  }

  #[test]
  fn refusals_create_nothing() {
    let connection = database();
    let blank_name = OrderRecord::Item(Item {
      sku: Some("NEW".into()),
      name: "  ".into(),
      ..Item::default()
    });
    let negative_cost = OrderRecord::Item(Item {
      sku: Some("NEW".into()),
      name: "New".into(),
      cost: Some(-1.0),
      ..Item::default()
    });
    let refused = [
      (blank_name, None),
      (negative_cost, None),
      (item(""), None),
      (item_box(None, Some(10)), None),
      (item_box(Some(1), Some(0)), None),
      (labour(None), None),
      (labour(Some(0)), None),
      (labour(Some(30)), link(1, 1.0)),
      // Unknown vendor: item row is rolled back.
      (item("WB-18"), link(9, 1.0)),
      // Unknown item inside.
      (item_box(Some(9), Some(10)), None),
    ];
    for (record, vendor_link) in refused {
      assert!(create(&connection, record, vendor_link).is_err());
    }
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM item"), 1);
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM item_box"), 0);
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM labour"), 1);
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM junc_item_vendor"),
      0
    );
  }

  #[test]
  fn record_json_shape() {
    let record: OrderRecord = serde_json::from_str(
      r#"{"box": {"id": 0, "sku": "B", "name": "B", "cost": null, "price": null,
          "quantity": 0, "containedItemId": 1, "containedQuantity": 4,
          "discountId": null, "taxClassId": null, "lowStockAt": null}}"#,
    )
    .unwrap();
    assert!(matches!(record, OrderRecord::ItemBox(_)));
    let link: OrderVendorLink = serde_json::from_str(r#"{"vendorId": 3, "cost": 2.5}"#).unwrap();
    assert_eq!((link.vendor_id, link.cost), (3, Some(2.5)));
  }
}
