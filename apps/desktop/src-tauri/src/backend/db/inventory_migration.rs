//! Assemblies got a stock `quantity`, and items, boxes and assemblies got a
//! low-stock threshold `low_stock_at` (SS-210). Items, boxes, labour and
//! assemblies got an `archived` flag (SS-264). A database made before those
//! changes does not have these columns, because `CREATE TABLE IF NOT EXISTS`
//! does not alter an existing table.

use super::database_connection::has_column;
use rusqlite::{Connection, Result};

/// Archived flag: 0 = active, 1 = archived (SS-264).
const ARCHIVED: &str = "BOOLEAN NOT NULL DEFAULT 0";

/// New columns as `(table, column, type)`, in schema order. `ADD COLUMN` puts
/// a column last, as in soteria-schema.sql.
const NEW_COLUMNS: [(&str, &str, &str); 8] = [
  ("assembly", "quantity", "INT"),
  ("assembly", "low_stock_at", "INT"),
  ("item", "low_stock_at", "INT"),
  ("item_box", "low_stock_at", "INT"),
  ("item", "archived", ARCHIVED),
  ("item_box", "archived", ARCHIVED),
  ("labour", "archived", ARCHIVED),
  ("assembly", "archived", ARCHIVED),
];

/// Adds each column of [`NEW_COLUMNS`] that a table does not have yet, with
/// empty values (archived: 0). Does nothing on a new or an already migrated
/// database.
pub(crate) fn migrate_inventory(conn: &Connection) -> Result<()> {
  for (table, column, kind) in NEW_COLUMNS {
    if !has_column(conn, table, column)? {
      conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind};"))?;
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::database_connection::prepare;
  use crate::crud_tables::{Assembly, Item, ItemBox, Labour};

  fn columns(conn: &Connection, table: &str) -> Vec<String> {
    let mut statement = conn
      .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
      .unwrap();
    statement
      .query_map((table,), |row| row.get(0))
      .unwrap()
      .collect::<Result<_>>()
      .unwrap()
  }

  /// Database of previous version, with one item, box, assembly and labour.
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(include_str!("prev_schema_for_test.sql"))
      .unwrap();
    conn
      .execute_batch(
        "INSERT INTO item (id, sku, name, quantity) VALUES (1, 'ITM-1', 'Pad', 4);
         INSERT INTO item_box (id, sku, name, quantity, contained_item_id, contained_quantity)
           VALUES (1, 'BOX-1', 'Pad box', 2, 1, 4);
         INSERT INTO assembly (id, sku, name, price) VALUES (1, 'ASM-1', 'Kit', 10.0);
         INSERT INTO labour (id, sku, name) VALUES (1, 'LAB-1', 'Fit');",
      )
      .unwrap();
    assert!(!has_column(&conn, "item", "low_stock_at").unwrap());
    assert!(!has_column(&conn, "labour", "archived").unwrap());
    conn
  }

  #[test]
  fn adds_empty_columns_to_an_old_database() {
    let conn = old_database();
    prepare(&conn).unwrap();

    let item = conn
      .query_row("SELECT * FROM item WHERE id = 1", (), Item::from_row)
      .unwrap();
    assert_eq!(item.quantity, Some(4));
    assert_eq!(item.low_stock_at, None);
    let item_box = conn
      .query_row("SELECT * FROM item_box WHERE id = 1", (), ItemBox::from_row)
      .unwrap();
    assert_eq!(item_box.contained_quantity, Some(4));
    assert_eq!(item_box.low_stock_at, None);
    let assembly = conn
      .query_row(
        "SELECT * FROM assembly WHERE id = 1",
        (),
        Assembly::from_row,
      )
      .unwrap();
    assert_eq!(assembly.price, Some(10.0));
    assert_eq!((assembly.quantity, assembly.low_stock_at), (None, None));
    let labour = conn
      .query_row("SELECT * FROM labour WHERE id = 1", (), Labour::from_row)
      .unwrap();
    assert_eq!(labour.name, "Fit");
    // Existing records stay active (SS-264).
    assert!(!(item.archived || item_box.archived || assembly.archived || labour.archived));
  }

  #[test]
  fn second_run_changes_nothing() {
    let conn = old_database();
    prepare(&conn).unwrap();
    conn
      .execute(
        "UPDATE item SET low_stock_at = 3, archived = 1 WHERE id = 1",
        (),
      )
      .unwrap();
    let before = columns(&conn, "item");

    prepare(&conn).unwrap();
    migrate_inventory(&conn).unwrap();

    assert_eq!(columns(&conn, "item"), before);
    let (threshold, archived): (i64, bool) = conn
      .query_row(
        "SELECT low_stock_at, archived FROM item WHERE id = 1",
        (),
        |row| Ok((row.get(0)?, row.get(1)?)),
      )
      .unwrap();
    assert_eq!((threshold, archived), (3, true));
  }

  #[test]
  fn new_and_migrated_databases_have_same_column_order() {
    let migrated = old_database();
    prepare(&migrated).unwrap();
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();

    for table in ["item", "item_box", "labour", "assembly"] {
      assert_eq!(columns(&migrated, table), columns(&new, table), "{table}");
      assert_eq!(
        columns(&new, table).last().map(String::as_str),
        Some("archived"),
        "{table}"
      );
    }
  }

  /// Generic read (`SELECT *` with `from_row`) on test data.
  #[test]
  fn generic_read_returns_new_fields() {
    let conn = Connection::open_in_memory().unwrap();
    prepare(&conn).unwrap();
    conn
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();

    let kit = conn
      .query_row(
        "SELECT * FROM assembly WHERE id = 1",
        (),
        Assembly::from_row,
      )
      .unwrap();
    assert_eq!((kit.quantity, kit.low_stock_at), (Some(2), Some(2)));
    let battery = conn
      .query_row("SELECT * FROM item WHERE id = 4", (), Item::from_row)
      .unwrap();
    assert_eq!(battery.low_stock_at, Some(10));
    let pack = conn
      .query_row("SELECT * FROM item_box WHERE id = 4", (), ItemBox::from_row)
      .unwrap();
    assert_eq!(pack.low_stock_at, Some(4));
  }
}
