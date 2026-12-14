//! Purchase orders moved from a text `status` and single `item_id` and
//! `item_box_id` columns to a `status_id` and line tables with quantities
//! (SS-212). A database made before that change still has old columns,
//! because `CREATE TABLE IF NOT EXISTS` does not alter an existing table.

use super::database_connection::{has_column, without_foreign_keys};
use rusqlite::{Connection, Result};

/// Old item box columns: `item_box_id`, or `box_id` in older databases.
const OLD_BOX_COLUMNS: [&str; 2] = ["item_box_id", "box_id"];

/// Upgrades a database with old `purchase_order` columns: copies each item and
/// item box link into its line table (quantity 1), then rebuilds
/// `purchase_order` with text status mapped to `status_id` (Pending 1,
/// In Transit 2, Received 3, anything else 1). Links to rows that no longer
/// exist are dropped. Does nothing on a new or an already migrated database.
pub(crate) fn migrate_purchase_orders(conn: &Connection) -> Result<()> {
  if !has_column(conn, "purchase_order", "status")? {
    return Ok(());
  }
  let has_item = has_column(conn, "purchase_order", "item_id")?;
  let mut box_columns = Vec::new();
  for column in OLD_BOX_COLUMNS {
    if has_column(conn, "purchase_order", column)? {
      box_columns.push(column);
    }
  }

  without_foreign_keys(conn, |conn| {
    if has_item {
      conn.execute_batch(
        "INSERT OR IGNORE INTO junc_purchase_order_item (purchase_order_id, item_id, quantity)
           SELECT id, item_id, 1 FROM purchase_order
           WHERE item_id IN (SELECT id FROM item);",
      )?;
    }
    for column in &box_columns {
      conn.execute_batch(&format!(
        "INSERT OR IGNORE INTO junc_purchase_order_item_box (purchase_order_id, item_box_id, quantity)
           SELECT id, {column}, 1 FROM purchase_order
           WHERE {column} IN (SELECT id FROM item_box);"
      ))?;
    }

    // Same definition as in soteria-schema.sql. Column order matters: CRUD
    // macro reads columns by position.
    conn.execute_batch(
      "CREATE TABLE purchase_order_new (
         id                   INTEGER PRIMARY KEY  ,
         order_id             TEXT NOT NULL    ,
         name                 TEXT NOT NULL    ,
         vendor_id            INTEGER   ,
         order_date           DATE NOT NULL    ,
         arrival_date         DATE     ,
         status_id            INTEGER NOT NULL   ,
         FOREIGN KEY ( vendor_id ) REFERENCES vendor( id )  ,
         FOREIGN KEY ( status_id ) REFERENCES po_status( id )
       );
       INSERT INTO purchase_order_new (id, order_id, name, vendor_id, order_date, arrival_date, status_id)
         SELECT id, order_id, name, vendor_id, order_date, arrival_date,
                CASE lower(trim(status))
                  WHEN 'in transit' THEN 2
                  WHEN 'received' THEN 3
                  ELSE 1
                END
         FROM purchase_order;
       DROP TABLE purchase_order;
       ALTER TABLE purchase_order_new RENAME TO purchase_order;",
    )
  })
}

/// Status 3 was "Received" before SS-259. Id stays, so each order keeps its
/// status. Does nothing after first run.
pub(crate) fn rename_received_status(conn: &Connection) -> Result<()> {
  conn.execute(
    "UPDATE po_status SET name = 'Finished' WHERE id = 3 AND name = 'Received'",
    (),
  )?;
  Ok(())
}

/// Columns that PO lines got in SS-259, as `(column, type)`, in schema order.
const NEW_LINE_COLUMNS: [(&str, &str); 2] = [("cost", "REAL"), ("received_quantity", "INTEGER")];

/// Adds each column of [`NEW_LINE_COLUMNS`] that a PO line table does not have
/// yet, with empty values. `ADD COLUMN` puts a column last, as in
/// soteria-schema.sql. Does nothing on a new or an already migrated database.
pub(crate) fn add_line_columns(conn: &Connection) -> Result<()> {
  for table in ["junc_purchase_order_item", "junc_purchase_order_item_box"] {
    for (column, kind) in NEW_LINE_COLUMNS {
      if !has_column(conn, table, column)? {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind};"))?;
      }
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  const SCHEMA: &str = include_str!("../../../../db/soteria-schema.sql");

  fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, (), |row| row.get(0)).unwrap()
  }

  /// Database from before SS-212: old `purchase_order` columns, with order 1
  /// linked to item 1 and item box 1, order 2 to item 9 (deleted since), and
  /// order 3 without links.
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE purchase_order (
           id INTEGER PRIMARY KEY, order_id TEXT NOT NULL, name TEXT NOT NULL,
           vendor_id INTEGER, order_date DATE NOT NULL, arrival_date DATE,
           status TEXT, item_id INT, item_box_id INT);",
      )
      .unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
      .execute_batch(
        "INSERT INTO vendor (id, name) VALUES (1, 'Parts Inc');
         INSERT INTO item (id, name) VALUES (1, 'Brake pads');
         INSERT INTO item_box (id, name) VALUES (1, 'Brake pads box');
         INSERT INTO purchase_order
           (id, order_id, name, vendor_id, order_date, arrival_date, status, item_id, item_box_id)
           VALUES (1, 'PO-1', 'Brake restock', 1, '2026-09-01', '2026-09-04', 'Received', 1, 1),
                  (2, 'PO-2', 'Old order', 1, '2026-09-02', NULL, ' in transit ', 9, NULL),
                  (3, 'PO-3', 'Odd order', NULL, '2026-09-03', NULL, 'weird', NULL, NULL);",
      )
      .unwrap();
    conn
  }

  #[test]
  fn upgrades_old_columns_to_status_id_and_lines() {
    let conn = old_database();
    // Two app starts.
    migrate_purchase_orders(&conn).unwrap();
    migrate_purchase_orders(&conn).unwrap();

    assert!(!has_column(&conn, "purchase_order", "status").unwrap());
    assert!(!has_column(&conn, "purchase_order", "item_id").unwrap());
    assert_eq!(
      count(&conn, "SELECT status_id FROM purchase_order WHERE id = 1"),
      3
    );
    assert_eq!(
      count(&conn, "SELECT status_id FROM purchase_order WHERE id = 2"),
      2
    );
    assert_eq!(
      count(&conn, "SELECT status_id FROM purchase_order WHERE id = 3"),
      1
    );

    // Existing item and item box become lines with quantity 1.
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_purchase_order_item
         WHERE purchase_order_id = 1 AND item_id = 1 AND quantity = 1"
      ),
      1
    );
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_purchase_order_item_box
         WHERE purchase_order_id = 1 AND item_box_id = 1 AND quantity = 1"
      ),
      1
    );
    // Link to deleted item 9 is dropped.
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_purchase_order_item WHERE purchase_order_id = 2"
      ),
      0
    );

    // Order fields are kept.
    let (order_id, name, vendor, ordered, arrival): (String, String, i64, String, String) = conn
      .query_row(
        "SELECT order_id, name, vendor_id, order_date, arrival_date
         FROM purchase_order WHERE id = 1",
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
    assert_eq!(order_id, "PO-1");
    assert_eq!(name, "Brake restock");
    assert_eq!(vendor, 1);
    assert_eq!(ordered, "2026-09-01");
    assert_eq!(arrival, "2026-09-04");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM purchase_order"), 3);

    // Foreign keys are on again.
    assert_eq!(count(&conn, "PRAGMA foreign_keys"), 1);
  }

  #[test]
  fn copies_older_box_id_column() {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE purchase_order (
           id INTEGER PRIMARY KEY, order_id TEXT NOT NULL, name TEXT NOT NULL,
           vendor_id INTEGER, order_date DATE NOT NULL, arrival_date DATE,
           status TEXT, item_id INT, box_id INT);",
      )
      .unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
      .execute_batch(
        "INSERT INTO item_box (id, name) VALUES (1, 'Brake pads box');
         INSERT INTO purchase_order (id, order_id, name, order_date, status, box_id)
           VALUES (1, 'PO-1', 'Box order', '2026-09-01', 'Pending', 1);",
      )
      .unwrap();
    migrate_purchase_orders(&conn).unwrap();

    assert!(!has_column(&conn, "purchase_order", "box_id").unwrap());
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_purchase_order_item_box
         WHERE purchase_order_id = 1 AND item_box_id = 1 AND quantity = 1"
      ),
      1
    );
  }

  #[test]
  fn leaves_new_database_unchanged() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    let statuses =
      "SELECT group_concat(status_id) FROM (SELECT status_id FROM purchase_order ORDER BY id)";
    let before: String = conn.query_row(statuses, (), |row| row.get(0)).unwrap();
    let orders = count(&conn, "SELECT COUNT(*) FROM purchase_order");

    migrate_purchase_orders(&conn).unwrap();

    let after: String = conn.query_row(statuses, (), |row| row.get(0)).unwrap();
    assert_eq!(after, before);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM purchase_order"), orders);
  }
}

#[cfg(test)]
mod status_tests {
  use super::*;
  use crate::backend::db::database_connection::prepare;

  fn name(conn: &Connection, id: i64) -> String {
    conn
      .query_row("SELECT name FROM po_status WHERE id = ?1", (id,), |row| {
        row.get(0)
      })
      .unwrap()
  }

  /// Database from before SS-259: status 3 is "Received", order 1 has it.
  #[test]
  fn renames_received_and_keeps_order_status() {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE po_status (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         INSERT INTO po_status VALUES (1, 'Pending'), (2, 'In Transit'), (3, 'Received');",
      )
      .unwrap();
    prepare(&conn).unwrap();
    conn
      .execute_batch(
        "INSERT INTO purchase_order (id, order_id, name, order_date, status_id)
           VALUES (1, 'PO-1', 'Old', '2026-09-01', 3);",
      )
      .unwrap();
    // Second app start.
    prepare(&conn).unwrap();

    assert_eq!(name(&conn, 3), "Finished");
    let rows: i64 = conn
      .query_row("SELECT COUNT(*) FROM po_status", (), |row| row.get(0))
      .unwrap();
    assert_eq!(rows, 3);
    let status: i64 = conn
      .query_row(
        "SELECT status_id FROM purchase_order WHERE id = 1",
        (),
        |row| row.get(0),
      )
      .unwrap();
    assert_eq!(status, 3);
  }

  #[test]
  fn new_database_has_finished() {
    let conn = Connection::open_in_memory().unwrap();
    prepare(&conn).unwrap();
    assert_eq!(
      (name(&conn, 1), name(&conn, 2), name(&conn, 3)),
      ("Pending".into(), "In Transit".into(), "Finished".into())
    );
  }

  fn line_columns(conn: &Connection, table: &str) -> Vec<String> {
    let mut statement = conn
      .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
      .unwrap();
    statement
      .query_map((table,), |row| row.get(0))
      .unwrap()
      .collect::<Result<_>>()
      .unwrap()
  }

  /// Line tables of SS-253 (with `id`, without `cost`): lines stay, with
  /// empty cost and received quantity.
  #[test]
  fn old_lines_get_empty_cost_and_received_quantity() {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE junc_purchase_order_item (
           id INTEGER PRIMARY KEY, purchase_order_id INTEGER NOT NULL,
           item_id INTEGER NOT NULL, quantity INTEGER NOT NULL DEFAULT 1);
         CREATE TABLE junc_purchase_order_item_box (
           id INTEGER PRIMARY KEY, purchase_order_id INTEGER NOT NULL,
           item_box_id INTEGER NOT NULL, quantity INTEGER NOT NULL DEFAULT 1);
         INSERT INTO junc_purchase_order_item VALUES (1, 1, 1, 5);
         INSERT INTO junc_purchase_order_item_box VALUES (1, 1, 1, 2);",
      )
      .unwrap();
    prepare(&conn).unwrap();
    prepare(&conn).unwrap();

    let line: (i64, Option<f64>, Option<i64>) = conn
      .query_row(
        "SELECT quantity, cost, received_quantity FROM junc_purchase_order_item",
        (),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
      )
      .unwrap();
    assert_eq!(line, (5, None, None));
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();
    for table in ["junc_purchase_order_item", "junc_purchase_order_item_box"] {
      assert_eq!(line_columns(&conn, table), line_columns(&new, table));
    }
  }
}
