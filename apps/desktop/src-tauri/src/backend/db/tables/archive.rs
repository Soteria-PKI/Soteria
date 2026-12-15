//! Archive, restore and delete of items, boxes, labour and assemblies
//! (SS-264). An archived record keeps all its links: service, order and
//! purchase order lines, vendor links, tags, box contents and assembly lines.
//! Pickers (`read_active_*`) and reorder list leave archived records out;
//! open service orders and purchase orders that have them keep working.

use super::complete_assembly::{self, CompleteAssembly, kit_stock, unbuild};
use super::complete_service::{in_transaction, open, sql};
use super::crud_tables::{Assembly, Item, ItemBox, Labour};
use super::inventory::{InventoryType, usage, vendor_links};
use super::tags::delete_unused;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::Deserialize;
use ts_rs::TS;

/// What happens to kits in stock when their assembly is archived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum KitChoice {
  /// Unbuild all kits: their items go back to stock.
  Unbuild,
  /// Set kit stock to 0: items do not go back to stock.
  Discard,
}

/// Error of an archive of an assembly with kits in stock and no [`KitChoice`].
pub(crate) const KIT_CHOICE_NEEDED: &str =
  "This assembly has kits in stock. Choose to unbuild or discard them before you archive it.";

/// Error of a delete of an assembly with kits in stock and no [`KitChoice`].
pub(crate) const KIT_CHOICE_NEEDED_DELETE: &str =
  "This assembly has kits in stock. Choose to unbuild or discard them before you delete it.";

/// Error of a delete of a record that something uses.
pub(crate) const IN_USE: &str =
  "This record is in use, so it cannot be deleted. Archive it instead.";

pub(crate) const ALREADY_ARCHIVED: &str = "This record is already archived.";

pub(crate) const NOT_ARCHIVED: &str = "This record is not archived.";

/// Error of a change to an archived record.
pub(crate) const ARCHIVED_RECORD: &str = "This record is archived. Restore it to change it.";

/// Refuses a change to record `id` of `table` (item, item_box, labour or
/// assembly) while it is archived. An unknown record passes: callers give
/// their own error for it.
pub(crate) fn refuse_archived(connection: &Connection, table: &str, id: i64) -> Result<(), String> {
  let archived: Option<bool> = sql(
    connection
      .query_row(
        &format!("SELECT archived FROM {table} WHERE id = ?1"),
        (id,),
        |row| row.get(0),
      )
      .optional(),
  )?;
  if archived == Some(true) {
    return Err(ARCHIVED_RECORD.into());
  }
  Ok(())
}

/// Archives record `id` of type `kind`, in one transaction. Refused for an
/// item on an active assembly. An assembly with kits in stock needs
/// `kit_choice`; stock of other types stays as it is.
#[tauri::command]
pub(crate) fn archive_inventory(
  kind: InventoryType,
  id: i64,
  kit_choice: Option<KitChoice>,
) -> Result<(), String> {
  in_transaction(|connection| archive(connection, kind, id, kit_choice))
}

/// Makes archived record `id` of type `kind` active again.
#[tauri::command]
pub(crate) fn restore_inventory(kind: InventoryType, id: i64) -> Result<(), String> {
  in_transaction(|connection| restore(connection, kind, id))
}

/// Deletes record `id` of type `kind` with its tag links, vendor links and
/// assembly lines, in one transaction. Refused while anything uses it (see
/// `inventory::usage`). An assembly with kits in stock needs `kit_choice`.
#[tauri::command]
pub(crate) fn delete_inventory(
  kind: InventoryType,
  id: i64,
  kit_choice: Option<KitChoice>,
) -> Result<(), String> {
  in_transaction(|connection| delete(connection, kind, id, kit_choice))
}

pub(crate) fn archive(
  connection: &Connection,
  kind: InventoryType,
  id: i64,
  kit_choice: Option<KitChoice>,
) -> Result<(), String> {
  if is_archived(connection, kind, id)? {
    return Err(ALREADY_ARCHIVED.into());
  }
  match kind {
    InventoryType::Item => {
      if let Some(assembly) = active_assembly_with(connection, id)? {
        return Err(format!("Remove this item from {assembly} first."));
      }
    }
    InventoryType::Assembly => remove_kits(connection, id, kit_choice, KIT_CHOICE_NEEDED)?,
    InventoryType::ItemBox | InventoryType::Labour => {}
  }
  set_archived(connection, kind, id, true)
}

pub(crate) fn restore(connection: &Connection, kind: InventoryType, id: i64) -> Result<(), String> {
  if !is_archived(connection, kind, id)? {
    return Err(NOT_ARCHIVED.into());
  }
  // An active assembly has active items only, as archive of an item says.
  let blocking = match kind {
    InventoryType::Assembly => archived_item_on(connection, id)?,
    InventoryType::Item | InventoryType::ItemBox | InventoryType::Labour => None,
  };
  if let Some(item) = blocking {
    return Err(format!("Restore or remove {item} first."));
  }
  set_archived(connection, kind, id, false)
}

/// Name of first archived item (by name) on assembly `id`.
fn archived_item_on(connection: &Connection, id: i64) -> Result<Option<String>, String> {
  sql(
    connection
      .query_row(
        "SELECT item.name
         FROM junc_assembly_item AS line JOIN item ON item.id = line.item_id
         WHERE line.assembly_id = ?1 AND item.archived = 1
         ORDER BY item.name LIMIT 1",
        (id,),
        |row| row.get(0),
      )
      .optional(),
  )
}

pub(crate) fn delete(
  connection: &Connection,
  kind: InventoryType,
  id: i64,
  kit_choice: Option<KitChoice>,
) -> Result<(), String> {
  // Also refuses an unknown record.
  is_archived(connection, kind, id)?;
  if sql(usage(connection, kind, id))?.total() > 0 {
    return Err(IN_USE.into());
  }
  if kind == InventoryType::Assembly {
    remove_kits(connection, id, kit_choice, KIT_CHOICE_NEEDED_DELETE)?;
  }
  let table = kind.table();
  sql(connection.execute(
    &format!("DELETE FROM junc_{table}_tag WHERE {table}_id = ?1"),
    (id,),
  ))?;
  if let Some(links) = vendor_links(kind) {
    sql(connection.execute(&format!("DELETE FROM {links} WHERE {table}_id = ?1"), (id,)))?;
  }
  if kind == InventoryType::Assembly {
    sql(connection.execute(
      "DELETE FROM junc_assembly_item WHERE assembly_id = ?1",
      (id,),
    ))?;
  }
  sql(connection.execute(&format!("DELETE FROM {table} WHERE id = ?1"), (id,)))?;
  sql(delete_unused(connection))?;
  Ok(())
}

/// Sets kit stock of assembly `id` to 0 as `kit_choice` says, when it is
/// above 0. Without a choice, `needed` is the error.
fn remove_kits(
  connection: &Connection,
  id: i64,
  kit_choice: Option<KitChoice>,
  needed: &str,
) -> Result<(), String> {
  let (_, kits) = kit_stock(connection, id)?;
  if kits <= 0 {
    return Ok(());
  }
  match kit_choice {
    None => Err(needed.into()),
    Some(KitChoice::Unbuild) => unbuild(connection, id, kits).map(|_| ()),
    Some(KitChoice::Discard) => {
      sql(connection.execute("UPDATE assembly SET quantity = 0 WHERE id = ?1", (id,)))?;
      Ok(())
    }
  }
}

/// Archived flag of record `id` of type `kind`; an error for an unknown one.
fn is_archived(connection: &Connection, kind: InventoryType, id: i64) -> Result<bool, String> {
  let table = kind.table();
  sql(
    connection
      .query_row(
        &format!("SELECT archived FROM {table} WHERE id = ?1"),
        (id,),
        |row| row.get(0),
      )
      .optional(),
  )?
  .ok_or_else(|| format!("{table} {id} not found"))
}

fn set_archived(
  connection: &Connection,
  kind: InventoryType,
  id: i64,
  archived: bool,
) -> Result<(), String> {
  sql(connection.execute(
    &format!("UPDATE {} SET archived = ?1 WHERE id = ?2", kind.table()),
    (archived, id),
  ))?;
  Ok(())
}

/// Name of first active assembly (by name) with a line of item `id`.
fn active_assembly_with(connection: &Connection, id: i64) -> Result<Option<String>, String> {
  sql(
    connection
      .query_row(
        "SELECT assembly.name
         FROM junc_assembly_item AS line JOIN assembly ON assembly.id = line.assembly_id
         WHERE line.item_id = ?1 AND assembly.archived = 0
         ORDER BY assembly.name LIMIT 1",
        (id,),
        |row| row.get(0),
      )
      .optional(),
  )
}

// ---- Reads for pickers: services, service orders, purchase orders ----------

/// Items that are not archived, by id.
#[tauri::command]
pub(crate) fn read_active_item() -> Result<Vec<Item>, String> {
  active(&open()?, Item::TABLE, Item::from_row)
}

/// Boxes that are not archived, by id.
#[tauri::command]
pub(crate) fn read_active_item_box() -> Result<Vec<ItemBox>, String> {
  active(&open()?, ItemBox::TABLE, ItemBox::from_row)
}

/// Labour that is not archived, by id.
#[tauri::command]
pub(crate) fn read_active_labour() -> Result<Vec<Labour>, String> {
  active(&open()?, Labour::TABLE, Labour::from_row)
}

/// Assemblies that are not archived, by id, without lines.
#[tauri::command]
pub(crate) fn read_active_assembly() -> Result<Vec<Assembly>, String> {
  active(&open()?, Assembly::TABLE, Assembly::from_row)
}

/// Assemblies that are not archived, with their lines, by name.
#[tauri::command]
pub(crate) fn read_active_complete_assembly() -> Result<Vec<CompleteAssembly>, String> {
  complete_assembly::read_list(&open()?, true)
}

pub(crate) fn active<T>(
  connection: &Connection,
  table: &str,
  map: fn(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, String> {
  sql(
    connection
      .prepare(&format!(
        "SELECT * FROM {table} WHERE archived = 0 ORDER BY id"
      ))
      .and_then(|mut statement| statement.query_map((), map)?.collect()),
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use InventoryType::{
    Assembly as AssemblyType, Item as ItemType, ItemBox as BoxType, Labour as LabourType,
  };

  /// Item 1 Pad (10 in stock, on assembly 1, vendor link, tag), item 2 Clip
  /// (4 in stock), item 3 Nut (unused), item 4 Bolt (5 in stock, on assembly
  /// 1), box 1 (holds item 2), labour 1,
  /// assembly 1 Brake kit (2 Pad + 1 Bolt per kit, 3 kits in stock), assembly
  /// 2 Old kit (archived, 1 Nut). Service 1 has labour 1 and item 2; order 1
  /// has item 2; purchase order 1 has box 1.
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
         INSERT INTO tag (id, name) VALUES (1, 'Brake'), (2, 'Shared');
         INSERT INTO item (id, sku, name, quantity) VALUES
           (1, 'I1', 'Pad', 10), (2, 'I2', 'Clip', 4), (3, 'I3', 'Nut', 0), (4, 'I4', 'Bolt', 5);
         INSERT INTO item_box (id, sku, name, quantity, contained_item_id, contained_quantity)
           VALUES (1, 'B1', 'Clip box', 2, 2, 10);
         INSERT INTO labour (id, sku, name) VALUES (1, 'L1', 'Fit');
         INSERT INTO assembly (id, sku, name, quantity, archived) VALUES
           (1, 'A1', 'Brake kit', 3, 0), (2, 'A2', 'Old kit', 0, 1);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
           (1, 1, 2), (1, 4, 1), (2, 3, 1);
         INSERT INTO junc_item_vendor (item_id, vendor_id, cost, preferred) VALUES (1, 1, 3.0, 1);
         INSERT INTO junc_item_vendor (item_id, vendor_id, cost, preferred) VALUES (3, 1, 1.0, 1);
         INSERT INTO junc_item_tag (tag_id, item_id) VALUES (1, 1), (1, 3), (2, 3);
         INSERT INTO junc_labour_tag (tag_id, labour_id) VALUES (2, 1);
         INSERT INTO junc_assembly_tag (tag_id, assembly_id) VALUES (1, 2);
         INSERT INTO service (id, name, status_id) VALUES (1, 'Brakes', 1);
         INSERT INTO junc_service_labour (service_id, labour_id, quantity) VALUES (1, 1, 1);
         INSERT INTO junc_service_item (service_id, item_id, quantity) VALUES (1, 2, 1);
         INSERT INTO service_order (id, date_created) VALUES (1, '2026-12-14');
         INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES (1, 2, 1);
         INSERT INTO purchase_order (id, order_id, name, order_date, status_id)
           VALUES (1, 'PO-1', 'Order', '2026-12-14', 1);
         INSERT INTO junc_purchase_order_item_box (purchase_order_id, item_box_id, quantity)
           VALUES (1, 1, 1);",
      )
      .unwrap();
    connection
  }

  /// Runs `work` in a transaction kept only on success, as the commands do.
  fn run<T>(
    connection: &Connection,
    work: impl FnOnce(&Connection) -> Result<T, String>,
  ) -> Result<T, String> {
    let transaction = connection.unchecked_transaction().unwrap();
    let result = work(&transaction);
    if result.is_ok() {
      transaction.commit().unwrap();
    }
    result
  }

  fn count(connection: &Connection, query: &str) -> i64 {
    connection.query_row(query, (), |row| row.get(0)).unwrap()
  }

  fn archived(connection: &Connection, kind: InventoryType, id: i64) -> bool {
    is_archived(connection, kind, id).unwrap()
  }

  fn stock(connection: &Connection, table: &str, id: i64) -> i64 {
    count(
      connection,
      &format!("SELECT quantity FROM {table} WHERE id = {id}"),
    )
  }

  /// Row counts of every link table that an archive must keep.
  fn links(connection: &Connection) -> Vec<i64> {
    [
      "junc_assembly_item",
      "junc_item_vendor",
      "junc_item_tag",
      "junc_labour_tag",
      "junc_assembly_tag",
      "junc_service_labour",
      "junc_service_item",
      "junc_service_order_item",
      "junc_purchase_order_item_box",
      "item_box WHERE contained_item_id IS NOT NULL",
    ]
    .iter()
    .map(|table| count(connection, &format!("SELECT COUNT(*) FROM {table}")))
    .collect()
  }

  #[test]
  fn archive_and_restore_keep_links() {
    let connection = database();
    let before = links(&connection);
    for (kind, id) in [(ItemType, 2), (BoxType, 1), (LabourType, 1)] {
      run(&connection, |c| archive(c, kind, id, None)).unwrap();
      assert!(archived(&connection, kind, id), "{kind:?}");
    }
    assert_eq!(links(&connection), before);

    for (kind, id) in [(ItemType, 2), (BoxType, 1), (LabourType, 1)] {
      run(&connection, |c| restore(c, kind, id)).unwrap();
      assert!(!archived(&connection, kind, id), "{kind:?}");
    }
    assert_eq!(links(&connection), before);
  }

  #[test]
  fn archive_with_stock_keeps_stock() {
    let connection = database();
    run(&connection, |c| archive(c, ItemType, 2, None)).unwrap();
    run(&connection, |c| archive(c, BoxType, 1, None)).unwrap();
    assert_eq!(stock(&connection, "item", 2), 4);
    assert_eq!(stock(&connection, "item_box", 1), 2);
  }

  #[test]
  fn refuses_twice_and_unknown_records() {
    let connection = database();
    assert_eq!(
      run(&connection, |c| archive(c, AssemblyType, 2, None)).unwrap_err(),
      ALREADY_ARCHIVED
    );
    assert_eq!(
      run(&connection, |c| restore(c, LabourType, 1)).unwrap_err(),
      NOT_ARCHIVED
    );
    assert_eq!(
      run(&connection, |c| archive(c, ItemType, 9, None)).unwrap_err(),
      "item 9 not found"
    );
    assert!(run(&connection, |c| restore(c, BoxType, 9)).is_err());
    assert!(run(&connection, |c| delete(c, LabourType, 9, None)).is_err());
  }

  #[test]
  fn item_on_active_assembly_is_refused() {
    let connection = database();
    run(&connection, |c| -> Result<(), String> {
      sql(c.execute_batch(
        "INSERT INTO assembly (id, sku, name) VALUES (3, 'A3', 'Axle kit');
           INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (3, 1, 1);",
      ))
    })
    .unwrap();
    // First active assembly by name.
    assert_eq!(
      run(&connection, |c| archive(c, ItemType, 1, None)).unwrap_err(),
      "Remove this item from Axle kit first."
    );
    assert!(!archived(&connection, ItemType, 1));
    // Item 3 is only on archived assembly 2.
    run(&connection, |c| archive(c, ItemType, 3, None)).unwrap();
    assert!(archived(&connection, ItemType, 3));
  }

  #[test]
  fn assembly_with_archived_item_is_not_restored() {
    let connection = database();
    // Item 3 Nut is only on archived assembly 2.
    run(&connection, |c| archive(c, ItemType, 3, None)).unwrap();
    assert_eq!(
      run(&connection, |c| restore(c, AssemblyType, 2)).unwrap_err(),
      "Restore or remove Nut first."
    );
    assert!(archived(&connection, AssemblyType, 2));

    run(&connection, |c| restore(c, ItemType, 3)).unwrap();
    run(&connection, |c| restore(c, AssemblyType, 2)).unwrap();
    assert!(!archived(&connection, AssemblyType, 2));
  }

  #[test]
  fn assembly_with_kits_needs_a_choice() {
    let connection = database();
    assert_eq!(
      run(&connection, |c| archive(c, AssemblyType, 1, None)).unwrap_err(),
      KIT_CHOICE_NEEDED
    );
    assert!(!archived(&connection, AssemblyType, 1));
    assert_eq!(stock(&connection, "assembly", 1), 3);
    assert_eq!(stock(&connection, "item", 1), 10);
  }

  #[test]
  fn unbuild_choice_gives_items_back() {
    let connection = database();
    run(&connection, |c| {
      archive(c, AssemblyType, 1, Some(KitChoice::Unbuild))
    })
    .unwrap();
    assert!(archived(&connection, AssemblyType, 1));
    assert_eq!(stock(&connection, "assembly", 1), 0);
    // 3 kits × 2 Pad and × 1 Bolt.
    assert_eq!(stock(&connection, "item", 1), 16);
    assert_eq!(stock(&connection, "item", 4), 8);
  }

  #[test]
  fn discard_choice_keeps_item_stock() {
    let connection = database();
    run(&connection, |c| {
      archive(c, AssemblyType, 1, Some(KitChoice::Discard))
    })
    .unwrap();
    assert!(archived(&connection, AssemblyType, 1));
    assert_eq!(stock(&connection, "assembly", 1), 0);
    assert_eq!(stock(&connection, "item", 1), 10);
    assert_eq!(stock(&connection, "item", 4), 5);
    // Its items can be archived now.
    run(&connection, |c| archive(c, ItemType, 1, None)).unwrap();
  }

  #[test]
  fn assembly_without_kits_needs_no_choice() {
    let connection = database();
    connection
      .execute("UPDATE assembly SET quantity = -1 WHERE id = 1", ())
      .unwrap();
    run(&connection, |c| archive(c, AssemblyType, 1, None)).unwrap();
    assert!(archived(&connection, AssemblyType, 1));
    assert_eq!(stock(&connection, "assembly", 1), -1);
  }

  #[test]
  fn delete_is_refused_while_in_use() {
    let connection = database();
    let before = links(&connection);
    // Item 1 on assembly 1, item 2 on a service, box 1 on a purchase order,
    // labour 1 on a service. Archived records still count.
    for (kind, id) in [(ItemType, 1), (ItemType, 2), (BoxType, 1), (LabourType, 1)] {
      assert_eq!(
        run(&connection, |c| delete(c, kind, id, None)).unwrap_err(),
        IN_USE,
        "{kind:?}"
      );
    }
    run(&connection, |c| archive(c, ItemType, 2, None)).unwrap();
    assert_eq!(
      run(&connection, |c| delete(c, ItemType, 2, None)).unwrap_err(),
      IN_USE
    );
    assert_eq!(links(&connection), before);
  }

  #[test]
  fn delete_removes_links_then_record() {
    let connection = database();
    // Item 3 is on assembly 2, which nothing uses: delete assembly 2 first.
    run(&connection, |c| delete(c, AssemblyType, 2, None)).unwrap();
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM junc_assembly_item WHERE assembly_id = 2"
      ),
      0
    );
    run(&connection, |c| delete(c, ItemType, 3, None)).unwrap();
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM item WHERE id = 3"),
      0
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM junc_item_vendor WHERE item_id = 3"
      ),
      0
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM junc_item_tag WHERE item_id = 3"
      ),
      0
    );
    // Tags of other records stay; no tag without a record.
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM junc_item_vendor"),
      1
    );
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM tag"), 2);
  }

  #[test]
  fn delete_of_assembly_with_kits_needs_a_choice() {
    let connection = database();
    // Assemblies with kits in stock that nothing uses.
    run(&connection, |c| -> Result<(), String> {
      sql(c.execute_batch(
        "INSERT INTO assembly (id, sku, name, quantity) VALUES
             (3, 'A3', 'Axle kit', 3), (4, 'A4', 'Hub kit', 2);
           INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
             (3, 1, 2), (4, 4, 1);",
      ))
    })
    .unwrap();
    assert_eq!(
      run(&connection, |c| delete(c, AssemblyType, 3, None)).unwrap_err(),
      KIT_CHOICE_NEEDED_DELETE
    );
    assert_eq!(stock(&connection, "assembly", 3), 3);

    run(&connection, |c| {
      delete(c, AssemblyType, 3, Some(KitChoice::Unbuild))
    })
    .unwrap();
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM assembly WHERE id = 3"),
      0
    );
    // 3 kits × 2 Pad back in stock.
    assert_eq!(stock(&connection, "item", 1), 16);

    run(&connection, |c| {
      delete(c, AssemblyType, 4, Some(KitChoice::Discard))
    })
    .unwrap();
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM assembly WHERE id = 4"),
      0
    );
    assert_eq!(stock(&connection, "item", 4), 5);
  }

  #[test]
  fn delete_drops_tags_that_no_record_has() {
    let connection = database();
    run(&connection, |c| -> Result<(), String> {
      sql(c.execute_batch(
        "INSERT INTO tag (id, name) VALUES (3, 'Only labour');
           INSERT INTO labour (id, sku, name) VALUES (2, 'L2', 'Spare');
           INSERT INTO junc_labour_tag (tag_id, labour_id) VALUES (3, 2);",
      ))
    })
    .unwrap();
    run(&connection, |c| delete(c, LabourType, 2, None)).unwrap();
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM tag WHERE id = 3"),
      0
    );
    assert_eq!(count(&connection, "SELECT COUNT(*) FROM tag"), 2);
  }

  #[test]
  fn active_reads_leave_archived_out() {
    let connection = database();
    run(&connection, |c| archive(c, ItemType, 2, None)).unwrap();
    run(&connection, |c| archive(c, BoxType, 1, None)).unwrap();
    run(&connection, |c| archive(c, LabourType, 1, None)).unwrap();

    let items: Vec<i64> = active(&connection, Item::TABLE, Item::from_row)
      .unwrap()
      .iter()
      .map(|item| item.id)
      .collect();
    assert_eq!(items, vec![1, 3, 4]);
    assert!(
      active(&connection, ItemBox::TABLE, ItemBox::from_row)
        .unwrap()
        .is_empty()
    );
    assert!(
      active(&connection, Labour::TABLE, Labour::from_row)
        .unwrap()
        .is_empty()
    );
    let assemblies: Vec<i64> = active(&connection, Assembly::TABLE, Assembly::from_row)
      .unwrap()
      .iter()
      .map(|assembly| assembly.id)
      .collect();
    assert_eq!(assemblies, vec![1]);
    let complete = complete_assembly::read_list(&connection, true).unwrap();
    assert_eq!(complete.len(), 1);
    // Full read keeps archived ones, with their flag.
    let all = complete_assembly::read_list(&connection, false).unwrap();
    let json = serde_json::to_value(&all).unwrap();
    assert_eq!(json[1]["assembly"]["name"], "Old kit");
    assert_eq!(json[1]["assembly"]["archived"], true);
    assert_eq!(json[0]["assembly"]["archived"], false);
  }

  /// Create makes an active record, whatever a form sends in `archived`, and
  /// a generic update keeps an archived record archived.
  #[test]
  fn generic_writes_do_not_change_archived() {
    let connection = database();
    let sent: Item = serde_json::from_value(serde_json::json!({
      "id": 2, "sku": "I2", "name": "Clip 2", "cost": null, "price": null,
      "quantity": 4, "discountId": null, "taxClassId": null, "lowStockAt": null
    }))
    .unwrap();
    assert!(!sent.archived);
    let new_id = sent.insert(&connection).unwrap();
    assert!(!archived(&connection, ItemType, new_id));

    run(&connection, |c| archive(c, ItemType, 2, None)).unwrap();
    assert_eq!(sent.update(&connection).unwrap(), 1);
    assert!(archived(&connection, ItemType, 2));
    let name: String = connection
      .query_row("SELECT name FROM item WHERE id = 2", (), |row| row.get(0))
      .unwrap();
    assert_eq!(name, "Clip 2");

    // A sent `archived: true` does not archive a new record.
    let mut archived_sent = sent;
    archived_sent.archived = true;
    archived_sent.sku = Some("I9".into());
    let new_id = archived_sent.insert(&connection).unwrap();
    assert!(!archived(&connection, ItemType, new_id));
  }

  /// `update_` commands use `update_active`; other commands their own check.
  #[test]
  fn archived_record_refuses_changes() {
    use super::super::inventory::{NewInventoryRecord, change_type, save_box};
    let connection = database();
    run(&connection, |c| archive(c, ItemType, 2, None)).unwrap();
    run(&connection, |c| archive(c, BoxType, 1, None)).unwrap();
    run(&connection, |c| archive(c, LabourType, 1, None)).unwrap();

    let read_item = |id: i64| {
      connection
        .query_row("SELECT * FROM item WHERE id = ?1", (id,), Item::from_row)
        .unwrap()
    };
    let mut clip = read_item(2);
    clip.name = "Clip 2".into();
    assert_eq!(
      clip.update_active(&connection).unwrap_err(),
      ARCHIVED_RECORD
    );
    let mut labour = connection
      .query_row("SELECT * FROM labour WHERE id = 1", (), Labour::from_row)
      .unwrap();
    labour.name = "Fit 2".into();
    assert_eq!(
      labour.update_active(&connection).unwrap_err(),
      ARCHIVED_RECORD
    );
    let mut old_kit = connection
      .query_row(
        "SELECT * FROM assembly WHERE id = 2",
        (),
        Assembly::from_row,
      )
      .unwrap();
    old_kit.name = "Older kit".into();
    assert_eq!(
      old_kit.update_active(&connection).unwrap_err(),
      ARCHIVED_RECORD
    );
    let mut clip_box = connection
      .query_row("SELECT * FROM item_box WHERE id = 1", (), ItemBox::from_row)
      .unwrap();
    clip_box.name = "Clip box 2".into();
    assert_eq!(
      run(&connection, |c| save_box(c, &clip_box)).unwrap_err(),
      ARCHIVED_RECORD
    );
    assert_eq!(read_item(2).name, "Clip");

    // Item 3 is unused and has no stock.
    run(&connection, |c| archive(c, ItemType, 3, None)).unwrap();
    let moved = run(&connection, |c| {
      change_type(
        c,
        ItemType,
        3,
        NewInventoryRecord::Assembly(complete_assembly::CompleteAssemblyInput {
          assembly: Assembly {
            sku: Some("I3".into()),
            name: "Nut".into(),
            ..Default::default()
          },
          items: Vec::new(),
        }),
      )
    });
    assert_eq!(moved.unwrap_err(), ARCHIVED_RECORD);

    // An active record still saves.
    let mut pad = read_item(1);
    pad.name = "Pad 2".into();
    assert_eq!(pad.update_active(&connection), Ok(1));
    assert_eq!(read_item(1).name, "Pad 2");
  }

  /// An open purchase order with an archived box still receives it.
  #[test]
  fn open_purchase_order_keeps_working() {
    use super::super::complete_purchase_order::{ReceiptInput, STATUS_IN_TRANSIT, receive};
    let connection = database();
    run(&connection, |c| archive(c, BoxType, 1, None)).unwrap();
    connection
      .execute(
        "UPDATE purchase_order SET status_id = ?1 WHERE id = 1",
        (STATUS_IN_TRANSIT,),
      )
      .unwrap();
    let receipt: ReceiptInput = serde_json::from_value(serde_json::json!({
      "purchaseOrderId": 1, "items": [],
      "itemBoxes": [{ "id": 1, "receivedQuantity": 5 }]
    }))
    .unwrap();
    run(&connection, |c| receive(c, &receipt)).unwrap();
    assert_eq!(stock(&connection, "item_box", 1), 7);
    assert!(archived(&connection, BoxType, 1));
  }

  #[test]
  fn kit_choice_json_shape() {
    let choice: KitChoice = serde_json::from_str("\"unbuild\"").unwrap();
    assert_eq!(choice, KitChoice::Unbuild);
    let choice: KitChoice = serde_json::from_str("\"discard\"").unwrap();
    assert_eq!(choice, KitChoice::Discard);
  }
}
