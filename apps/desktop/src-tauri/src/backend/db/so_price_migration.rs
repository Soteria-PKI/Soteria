//! Service order lines got frozen prices (SS-266): unit price, unit cost,
//! discount, and "changed" and "estimated" flags. A database made before that
//! change does not have these columns, because `CREATE TABLE IF NOT EXISTS`
//! does not alter an existing table.

use super::database_connection::has_column;
use super::tables::service_order_prices::{RECORD_KINDS, current_price};
use rusqlite::{Connection, Result};

/// New columns of each `junc_service_order_<kind>` table as `(column, type)`,
/// in schema order. `ADD COLUMN` puts a column last, as in soteria-schema.sql.
const NEW_COLUMNS: [(&str, &str); 6] = [
  ("unit_price", "REAL"),
  ("unit_cost", "REAL"),
  ("discount_amount", "REAL"),
  ("discount_percent", "REAL"),
  ("price_changed", "INTEGER NOT NULL DEFAULT 0"),
  ("price_estimated", "INTEGER NOT NULL DEFAULT 0"),
];

/// Adds each column of [`NEW_COLUMNS`] that a line table does not have yet,
/// then fills lines without a price (see [`fill_missing_line_prices`]). Does
/// nothing on a new or an already migrated database.
pub(crate) fn migrate_service_order_prices(conn: &Connection) -> Result<()> {
  for kind in RECORD_KINDS {
    let table = format!("junc_service_order_{kind}");
    for (column, definition) in NEW_COLUMNS {
      if !has_column(conn, &table, column)? {
        conn.execute_batch(&format!(
          "ALTER TABLE {table} ADD COLUMN {column} {definition};"
        ))?;
      }
    }
  }
  fill_missing_line_prices(conn)?;
  Ok(())
}

/// Gives each item, labour and assembly line without a unit price (lines
/// made before SS-266, in every status) current price, cost and discount of
/// its record, marked estimated (Q41). New lines always get a price, so a
/// second run changes nothing. Returns number of filled lines.
pub(crate) fn fill_missing_line_prices(conn: &Connection) -> Result<usize> {
  let transaction = conn.unchecked_transaction()?;
  let mut filled = 0;
  for kind in RECORD_KINDS {
    let table = format!("junc_service_order_{kind}");
    let lines: Vec<(i64, i64)> = transaction
      .prepare(&format!(
        "SELECT id, {kind}_id FROM {table} WHERE unit_price IS NULL"
      ))?
      .query_map((), |row| Ok((row.get(0)?, row.get(1)?)))?
      .collect::<Result<_>>()?;
    for (id, target) in lines {
      let price = current_price(&transaction, kind, target)?;
      filled += transaction.execute(
        &format!(
          "UPDATE {table} SET unit_price = ?1, unit_cost = ?2, discount_amount = ?3,
             discount_percent = ?4, price_estimated = 1
           WHERE id = ?5"
        ),
        (
          price.unit_price,
          price.unit_cost,
          price.discount_amount,
          price.discount_percent,
          id,
        ),
      )?;
    }
  }
  transaction.commit()?;
  Ok(filled)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::database_connection::prepare;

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

  /// `(unit_price, unit_cost, discount_amount, discount_percent, changed,
  /// estimated)` of each line of `table`, by id.
  type Row = (
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    bool,
    bool,
  );

  fn lines(conn: &Connection, table: &str) -> Vec<Row> {
    let mut statement = conn
      .prepare(&format!(
        "SELECT unit_price, unit_cost, discount_amount, discount_percent, price_changed,
           price_estimated FROM {table} ORDER BY id"
      ))
      .unwrap();
    statement
      .query_map((), |row| {
        Ok((
          row.get(0)?,
          row.get(1)?,
          row.get(2)?,
          row.get(3)?,
          row.get(4)?,
          row.get(5)?,
        ))
      })
      .unwrap()
      .collect::<Result<_>>()
      .unwrap()
  }

  /// Database of a previous version with orders in "En attente" and "Fini".
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(include_str!("prev_schema_for_test.sql"))
      .unwrap();
    conn
      .execute_batch(
        "INSERT INTO discount (id, discount_type, amount) VALUES (1, 'Percentage', 10), (2, 'Fixed', 5);
         INSERT INTO item (id, name, price, cost, quantity, discount_id) VALUES
           (1, 'Pad', 50.0, 20.0, 4, 1), (2, 'Bolt', NULL, NULL, 9, NULL);
         INSERT INTO labour (id, name, price, cost, discount_id) VALUES (1, 'Brake labour', 95.0, 40.0, 2);
         INSERT INTO assembly (id, name, price, cost) VALUES (1, 'Kit', 120.0, 70.0);
         INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01'), (2, '2026-01-02');
         INSERT INTO junc_service_order_item (service_order_id, item_id, quantity)
           VALUES (1, 1, 2), (2, 2, 1);
         INSERT INTO junc_service_order_labour (service_order_id, labour_id) VALUES (1, 1);
         INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity)
           VALUES (2, 1, 1);",
      )
      .unwrap();
    conn
  }

  #[test]
  fn upgrade_gives_old_lines_current_values_marked_estimated() {
    let conn = old_database();
    // A database from after SS-248 (order status) and before SS-266: order 2
    // is "Fini" before upgrade.
    conn
      .execute_batch(
        "PRAGMA foreign_keys = OFF;
         CREATE TABLE so_status (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         INSERT INTO so_status (id, name) VALUES
           (1, 'En attente'), (2, 'En cours'), (3, 'Fini'), (4, 'Archivé');
         ALTER TABLE service_order ADD COLUMN status_id INTEGER NOT NULL DEFAULT 1
           REFERENCES so_status( id );
         UPDATE service_order SET status_id = 3 WHERE id = 2;
         PRAGMA foreign_keys = ON;",
      )
      .unwrap();
    prepare(&conn).unwrap();

    // Lines of "Fini" order 2 are filled too.
    let finished: Vec<(i64, i64)> = conn
      .prepare(
        "SELECT service_order.status_id, COUNT(*) FROM junc_service_order_item AS line
           JOIN service_order ON service_order.id = line.service_order_id
         WHERE line.service_order_id = 2 AND line.unit_price IS NOT NULL
           AND line.price_estimated = 1
         GROUP BY service_order.status_id",
      )
      .unwrap()
      .query_map((), |row| Ok((row.get(0)?, row.get(1)?)))
      .unwrap()
      .collect::<Result<_>>()
      .unwrap();
    assert_eq!(finished, vec![(3, 1)]);

    assert_eq!(
      lines(&conn, "junc_service_order_item"),
      vec![
        (Some(50.0), Some(20.0), None, Some(10.0), false, true),
        // Empty price and cost count as 0.
        (Some(0.0), Some(0.0), None, None, false, true),
      ]
    );
    assert_eq!(
      lines(&conn, "junc_service_order_labour"),
      vec![(Some(95.0), Some(40.0), Some(5.0), None, false, true)]
    );
    assert_eq!(
      lines(&conn, "junc_service_order_assembly"),
      vec![(Some(120.0), Some(70.0), None, None, false, true)]
    );
  }

  #[test]
  fn second_start_changes_nothing() {
    let conn = old_database();
    prepare(&conn).unwrap();
    let before = lines(&conn, "junc_service_order_item");
    // A later price change does not reach frozen lines.
    conn
      .execute("UPDATE item SET price = 99.0 WHERE id = 1", ())
      .unwrap();

    prepare(&conn).unwrap();
    assert_eq!(fill_missing_line_prices(&conn).unwrap(), 0);
    assert_eq!(lines(&conn, "junc_service_order_item"), before);
  }

  #[test]
  fn new_and_migrated_databases_have_same_column_order() {
    let migrated = old_database();
    prepare(&migrated).unwrap();
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();

    for kind in RECORD_KINDS {
      let table = format!("junc_service_order_{kind}");
      assert_eq!(columns(&migrated, &table), columns(&new, &table), "{table}");
      assert_eq!(
        columns(&new, &table).last().map(String::as_str),
        Some("price_estimated")
      );
    }
    // Both have a service line table and one settings row.
    for conn in [&migrated, &new] {
      assert_eq!(columns(conn, "junc_service_order_service")[2], "service_id");
      let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM shop_settings", (), |row| row.get(0))
        .unwrap();
      assert_eq!(rows, 1);
    }
  }

  /// Test data is loaded after schema on a new database; its lines get
  /// prices at same start (`connect_database`).
  #[test]
  fn test_data_lines_get_prices() {
    let path = std::env::temp_dir().join(format!("soteria-ss266-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::connect_database(&path).unwrap();
    let conn = Connection::open(&path).unwrap();
    let missing: i64 = conn
      .query_row(
        "SELECT (SELECT COUNT(*) FROM junc_service_order_item WHERE unit_price IS NULL)
           + (SELECT COUNT(*) FROM junc_service_order_labour WHERE unit_price IS NULL)
           + (SELECT COUNT(*) FROM junc_service_order_assembly WHERE unit_price IS NULL)",
        (),
        |row| row.get(0),
      )
      .unwrap();
    drop(conn);
    let _ = std::fs::remove_file(&path);
    assert_eq!(missing, 0);
  }

  /// `connect_database` ignores an error of test data, and a failing
  /// statement drops rest of file: rows from its end must exist.
  #[test]
  fn test_data_loads_to_last_statement() {
    let path = std::env::temp_dir().join(format!("soteria-ss277-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    crate::connect_database(&path).unwrap();
    let conn = Connection::open(&path).unwrap();
    let last_rows: (i64, i64, Option<String>) = conn
      .query_row(
        "SELECT (SELECT COUNT(*) FROM appointment WHERE id = 24),
           (SELECT COUNT(*) FROM junc_purchase_order_item_box WHERE purchase_order_id = 15),
           (SELECT shop_name FROM shop_settings WHERE id = 1)",
        (),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
      )
      .unwrap();
    drop(conn);
    let _ = std::fs::remove_file(&path);
    assert_eq!(last_rows, (1, 1, Some("Garage Soteria".into())));
  }

  /// Upgrade of a copy of a real database: `SOTERIA_DB_COPY=<copy> cargo test
  /// real_copy_prices -- --ignored`. Each line gets a price, and a second
  /// start changes nothing.
  #[test]
  #[ignore]
  fn real_copy_prices() {
    let path = std::env::var("SOTERIA_DB_COPY").expect("SOTERIA_DB_COPY");
    crate::connect_database(std::path::Path::new(&path)).unwrap();
    let conn = Connection::open(&path).unwrap();
    let snapshot = |conn: &Connection| -> Vec<Vec<Row>> {
      RECORD_KINDS
        .iter()
        .map(|kind| lines(conn, &format!("junc_service_order_{kind}")))
        .collect()
    };
    let first = snapshot(&conn);
    assert!(
      first
        .iter()
        .flatten()
        .all(|line| line.0.is_some() && line.1.is_some())
    );
    crate::connect_database(std::path::Path::new(&path)).unwrap();
    assert_eq!(snapshot(&conn), first);
    println!(
      "lines: {:?}",
      first.iter().map(Vec::len).collect::<Vec<_>>()
    );
  }
}
