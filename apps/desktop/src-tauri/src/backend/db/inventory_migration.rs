//! Assemblies got a stock `quantity`, and items, boxes and assemblies got a
//! low-stock threshold `low_stock_at` (SS-210). A database made before that
//! change does not have these columns, because `CREATE TABLE IF NOT EXISTS`
//! does not alter an existing table.

use super::database_connection::has_column;
use rusqlite::{Connection, Result};

/// New columns as `(table, column, type)`, in schema order. `ADD COLUMN` puts
/// a column last, as in soteria-schema.sql.
const NEW_COLUMNS: [(&str, &str, &str); 4] = [
  ("assembly", "quantity", "INT"),
  ("assembly", "low_stock_at", "INT"),
  ("item", "low_stock_at", "INT"),
  ("item_box", "low_stock_at", "INT"),
];

/// Adds each column of [`NEW_COLUMNS`] that a table does not have yet, with
/// empty values. Does nothing on a new or an already migrated database.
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
  use crate::crud_tables::{Assembly, Item, ItemBox};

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

  /// Database of previous version, with one item, box and assembly.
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
         INSERT INTO assembly (id, sku, name, price) VALUES (1, 'ASM-1', 'Kit', 10.0);",
      )
      .unwrap();
    assert!(!has_column(&conn, "item", "low_stock_at").unwrap());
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
  }

  #[test]
  fn second_run_changes_nothing() {
    let conn = old_database();
    prepare(&conn).unwrap();
    conn
      .execute("UPDATE item SET low_stock_at = 3 WHERE id = 1", ())
      .unwrap();
    let before = columns(&conn, "item");

    prepare(&conn).unwrap();
    migrate_inventory(&conn).unwrap();

    assert_eq!(columns(&conn, "item"), before);
    let threshold: i64 = conn
      .query_row("SELECT low_stock_at FROM item WHERE id = 1", (), |row| {
        row.get(0)
      })
      .unwrap();
    assert_eq!(threshold, 3);
  }

  #[test]
  fn new_and_migrated_databases_have_same_column_order() {
    let migrated = old_database();
    prepare(&migrated).unwrap();
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();

    for table in ["item", "item_box", "assembly"] {
      assert_eq!(columns(&migrated, table), columns(&new, table), "{table}");
    }
    assert_eq!(
      columns(&new, "assembly").last().map(String::as_str),
      Some("low_stock_at")
    );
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
