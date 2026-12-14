//! Appointments got a time of day and a link to their service order, and
//! service-order labour lines got a quantity. `CREATE TABLE IF NOT EXISTS`
//! does not alter an existing table, so this adds missing columns. Each new
//! column goes last, as in schema, because CRUD macro reads columns by
//! position.

use super::database_connection::has_column;
use rusqlite::{Connection, Result};

/// Adds missing columns, then unique index on `appointment.service_order_id`
/// (one service order per appointment). Index is here, not in schema: schema
/// runs before migrations, and an old database has no such column yet.
/// Existing appointments get an invented time from their id, from 08:00 to
/// 16:30 in 30-minute steps. Changes nothing on an already migrated database.
pub(crate) fn migrate_appointments(conn: &Connection) -> Result<()> {
  if !has_column(conn, "appointment", "time_occurring")? {
    conn.execute_batch(
      "ALTER TABLE appointment ADD COLUMN time_occurring TEXT NOT NULL DEFAULT '09:00';
       UPDATE appointment SET time_occurring =
         printf('%02d:%02d', 8 + ((id * 7) % 18) / 2, (((id * 7) % 18) % 2) * 30);",
    )?;
  }
  if !has_column(conn, "appointment", "service_order_id")? {
    conn.execute_batch(
      "ALTER TABLE appointment ADD COLUMN service_order_id INTEGER
         REFERENCES service_order( id );",
    )?;
  }
  conn.execute_batch(
    "CREATE UNIQUE INDEX IF NOT EXISTS idx_appointment_service_order
       ON appointment ( service_order_id );",
  )?;
  if !has_column(conn, "junc_service_order_labour", "quantity")? {
    conn.execute_batch(
      "ALTER TABLE junc_service_order_labour ADD COLUMN quantity INTEGER NOT NULL DEFAULT 1;",
    )?;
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

  #[test]
  fn adds_missing_columns_with_invented_times() {
    // Tables in their shape before this change.
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE appointment (
           id INTEGER PRIMARY KEY, appointment_number INTEGER, date_taken DATE NOT NULL,
           date_occurring DATE NOT NULL, approved NUMERIC NOT NULL DEFAULT FALSE,
           service_id INTEGER, customer_id INTEGER);
         CREATE TABLE junc_service_order_labour (
           service_order_id INTEGER NOT NULL, labour_id INTEGER NOT NULL,
           PRIMARY KEY ( service_order_id, labour_id ));
         INSERT INTO appointment (id, date_taken, date_occurring)
           VALUES (1, '2026-09-15', '2026-09-20'), (2, '2026-09-15', '2026-09-21');
         INSERT INTO junc_service_order_labour VALUES (1, 1);",
      )
      .unwrap();
    // Schema runs first, as in connect_database.
    conn.execute_batch(SCHEMA).unwrap();

    migrate_appointments(&conn).unwrap();
    migrate_appointments(&conn).unwrap();

    // id 1 → slot 7 → 11:30; id 2 → slot 14 → 15:00.
    let time = |id: i64| -> String {
      conn
        .query_row(
          "SELECT time_occurring FROM appointment WHERE id = ?1",
          (id,),
          |row| row.get(0),
        )
        .unwrap()
    };
    assert_eq!(time(1), "11:30");
    assert_eq!(time(2), "15:00");
    assert_eq!(
      count(
        &conn,
        "SELECT quantity FROM junc_service_order_labour WHERE labour_id = 1"
      ),
      1
    );
    // One service order per appointment.
    conn
      .execute(
        "UPDATE appointment SET service_order_id = 5 WHERE id = 1",
        (),
      )
      .ok();
    assert!(
      conn
        .execute(
          "UPDATE appointment SET service_order_id = 5 WHERE id = 2",
          ()
        )
        .is_err()
    );
  }

  #[test]
  fn leaves_new_database_unchanged() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    migrate_appointments(&conn).unwrap();
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM appointment WHERE id = 1 AND time_occurring = '09:00'"
      ),
      1
    );
  }
}
