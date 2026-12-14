//! Items and boxes had one `vendor_id` column. Since SS-259 they have vendor
//! links (`junc_item_vendor`, `junc_item_box_vendor`): several vendors, each
//! with a cost, a vendor SKU and a preferred mark. A database made before
//! that change still has `vendor_id`, because `CREATE TABLE IF NOT EXISTS`
//! does not alter an existing table.

use super::database_connection::{has_column, without_foreign_keys};
use super::junction_migration::{column_names, new_table};
use rusqlite::{Connection, Result};

/// Tables with an old `vendor_id`, as `(table, link table)`.
const TABLES: [(&str, &str); 2] = [
  ("item", "junc_item_vendor"),
  ("item_box", "junc_item_box_vendor"),
];

/// For each table of [`TABLES`] with a `vendor_id`: makes 1 preferred link
/// for each row with an existing vendor (cost = row cost, no vendor SKU),
/// then rebuilds that table from soteria-schema.sql without `vendor_id`.
/// A `vendor_id` of a missing vendor is dropped. Does nothing on a new or an
/// already migrated database.
pub(crate) fn migrate_vendors(conn: &Connection) -> Result<()> {
  let mut old = Vec::new();
  for (table, links) in TABLES {
    if has_column(conn, table, "vendor_id")? {
      old.push((table, links));
    }
  }
  if old.is_empty() {
    return Ok(());
  }

  without_foreign_keys(conn, |conn| {
    for (table, links) in &old {
      conn.execute_batch(&format!(
        "INSERT OR IGNORE INTO {links} ({table}_id, vendor_id, cost, vendor_sku, preferred)
           SELECT id, vendor_id, cost, NULL, 1 FROM {table}
           WHERE vendor_id IN (SELECT id FROM vendor);"
      ))?;

      // SQLite refuses DROP COLUMN on a column with a foreign key.
      conn.execute_batch(&new_table(table)?)?;
      let new_columns = column_names(conn, &format!("{table}_new"))?;
      let columns = column_names(conn, table)?
        .into_iter()
        .filter(|c| new_columns.contains(c))
        .collect::<Vec<_>>()
        .join(", ");
      conn.execute_batch(&format!(
        "INSERT INTO {table}_new ({columns}) SELECT {columns} FROM {table};
         DROP TABLE {table};
         ALTER TABLE {table}_new RENAME TO {table};"
      ))?;
    }
    Ok(())
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::database_connection::prepare;
  use crate::crud_tables::{Item, ItemBox};

  fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, (), |row| row.get(0)).unwrap()
  }

  fn columns(conn: &Connection, table: &str) -> Vec<String> {
    column_names(conn, table).unwrap()
  }

  /// Database of a version before SS-259: item 1 (vendor 1, cost 4), item 2
  /// (no vendor), item 3 (vendor 9, missing), box 1 (vendor 2, no cost),
  /// box 2 (contains item 1, no vendor). Foreign keys are off for vendor 9,
  /// as in a database written without them.
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(include_str!("prev_schema_for_test.sql"))
      .unwrap();
    conn
      .execute_batch(
        "PRAGMA foreign_keys = OFF;
         INSERT INTO vendor (id, name) VALUES (1, 'Parts Inc'), (2, 'Box Co');
         INSERT INTO item (id, sku, name, cost, quantity, vendor_id)
           VALUES (1, 'I1', 'Pad', 4.0, 7, 1), (2, 'I2', 'Clip', 1.0, NULL, NULL),
                  (3, 'I3', 'Odd', 2.0, 1, 9);
         INSERT INTO item_box (id, sku, name, cost, quantity, contained_item_id,
                               contained_quantity, vendor_id)
           VALUES (1, 'B1', 'Pad box', NULL, 2, 1, 4, 2), (2, 'B2', 'Clip box', 3.0, 1, 2, 10, NULL);
         INSERT INTO purchase_order (id, order_id, name, order_date, status)
           VALUES (1, 'PO-1', 'Pads', '2026-09-01', 'Pending');
         PRAGMA foreign_keys = ON;",
      )
      .unwrap();
    conn
  }

  #[test]
  fn makes_preferred_links_and_drops_vendor_column() {
    let conn = old_database();
    // Two app starts.
    prepare(&conn).unwrap();
    prepare(&conn).unwrap();

    assert!(!has_column(&conn, "item", "vendor_id").unwrap());
    assert!(!has_column(&conn, "item_box", "vendor_id").unwrap());
    let link: (i64, i64, Option<f64>, Option<String>, bool) = conn
      .query_row(
        "SELECT item_id, vendor_id, cost, vendor_sku, preferred FROM junc_item_vendor",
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
    assert_eq!(link, (1, 1, Some(4.0), None, true));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM junc_item_vendor"), 1);
    let link: (i64, i64, Option<f64>, bool) = conn
      .query_row(
        "SELECT item_box_id, vendor_id, cost, preferred FROM junc_item_box_vendor",
        (),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
      )
      .unwrap();
    assert_eq!(link, (1, 2, None, true));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM junc_item_box_vendor"), 1);

    // Rows stay, with their values.
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM item"), 3);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM item_box"), 2);
    let pad = conn
      .query_row("SELECT * FROM item WHERE id = 1", (), Item::from_row)
      .unwrap();
    assert_eq!(
      (pad.sku.as_deref(), pad.cost, pad.quantity),
      (Some("I1"), Some(4.0), Some(7))
    );
    let pad_box = conn
      .query_row("SELECT * FROM item_box WHERE id = 1", (), ItemBox::from_row)
      .unwrap();
    assert_eq!(
      (pad_box.contained_item_id, pad_box.contained_quantity),
      (Some(1), Some(4))
    );
    // PO lines that point at items are not lost.
    conn
      .execute(
        "INSERT INTO junc_purchase_order_item (purchase_order_id, item_id, quantity) VALUES (1, 1, 2)",
        (),
      )
      .unwrap();
    assert_eq!(count(&conn, "PRAGMA foreign_keys"), 1);
    assert_eq!(
      count(&conn, "SELECT COUNT(*) FROM pragma_foreign_key_check"),
      0
    );
  }

  #[test]
  fn migrated_and_new_databases_have_same_columns() {
    let migrated = old_database();
    prepare(&migrated).unwrap();
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();
    for table in [
      "item",
      "item_box",
      "junc_item_vendor",
      "junc_item_box_vendor",
    ] {
      assert_eq!(columns(&migrated, table), columns(&new, table), "{table}");
    }
  }

  #[test]
  fn leaves_new_database_unchanged() {
    let conn = Connection::open_in_memory().unwrap();
    prepare(&conn).unwrap();
    conn
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    let links = count(&conn, "SELECT COUNT(*) FROM junc_item_vendor");
    let items = count(&conn, "SELECT COUNT(*) FROM item");

    migrate_vendors(&conn).unwrap();

    assert_eq!(count(&conn, "SELECT COUNT(*) FROM junc_item_vendor"), links);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM item"), items);
  }

  #[test]
  fn refuses_a_second_preferred_link() {
    let conn = Connection::open_in_memory().unwrap();
    prepare(&conn).unwrap();
    conn
      .execute_batch(
        "INSERT INTO vendor (id, name) VALUES (1, 'A'), (2, 'B');
         INSERT INTO item (id, name) VALUES (1, 'Pad');
         INSERT INTO junc_item_vendor (item_id, vendor_id, preferred) VALUES (1, 1, 1);",
      )
      .unwrap();
    assert!(
      conn
        .execute(
          "INSERT INTO junc_item_vendor (item_id, vendor_id, preferred) VALUES (1, 2, 1)",
          (),
        )
        .is_err()
    );
    assert!(
      conn
        .execute(
          "INSERT INTO junc_item_vendor (item_id, vendor_id, preferred) VALUES (1, 1, 0)",
          (),
        )
        .is_err()
    );
    conn
      .execute(
        "INSERT INTO junc_item_vendor (item_id, vendor_id, preferred) VALUES (1, 2, 0)",
        (),
      )
      .unwrap();
  }

  /// Migration check on a copy of a real database (never an original):
  /// `SOTERIA_DB_COPY=<copy> cargo test real_copy -- --ignored --nocapture`.
  /// Each old table keeps its row count; a second start changes nothing.
  #[test]
  #[ignore]
  fn real_copy() {
    let path = std::env::var("SOTERIA_DB_COPY").expect("SOTERIA_DB_COPY");
    let snapshot = || {
      let conn = Connection::open(&path).unwrap();
      let mut statement = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap();
      let tables = statement
        .query_map((), |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<Vec<_>>>()
        .unwrap();
      tables
        .into_iter()
        .map(|table| {
          let rows = count(&conn, &format!("SELECT COUNT(*) FROM {table}"));
          (table, rows)
        })
        .collect::<Vec<_>>()
    };
    let before = snapshot();
    println!("before: {before:?}");
    crate::connect_database(std::path::Path::new(&path)).unwrap();
    let first = snapshot();
    println!("after 1: {first:?}");
    let changed: Vec<_> = before
      .iter()
      .filter(|entry| !first.contains(entry))
      .collect();
    assert!(changed.is_empty(), "counts changed: {changed:?}");
    crate::connect_database(std::path::Path::new(&path)).unwrap();
    let second = snapshot();
    println!("after 2: {second:?}");
    assert_eq!(first, second);

    let conn = Connection::open(&path).unwrap();
    println!(
      "preferred: item {}, box {}",
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_item_vendor WHERE preferred = 1"
      ),
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_item_box_vendor WHERE preferred = 1"
      )
    );
    println!(
      "statuses: {:?}",
      conn
        .query_row(
          "SELECT group_concat(id || ' ' || name, ', ') FROM po_status",
          (),
          |row| row.get::<_, String>(0)
        )
        .unwrap()
    );
    assert_eq!(
      count(&conn, "SELECT COUNT(*) FROM pragma_foreign_key_check"),
      0
    );
  }
}
