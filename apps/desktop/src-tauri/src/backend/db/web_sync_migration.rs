//! Web portal connection (plan 011): web appointment id of an appointment,
//! version that web has of a service, and web settings and sync state of
//! shop. `CREATE TABLE IF NOT EXISTS` does not alter an existing table, so this
//! adds missing columns, last, as in soteria-schema.sql.

use super::database_connection::has_column;
use rusqlite::{Connection, Result};

/// New columns as `(table, column, type)`, in schema order. Only
/// `appointment.is_new` (SS-279) has a default (0: not new); other columns of
/// an old row get empty values.
const NEW_COLUMNS: [(&str, &str, &str); 8] = [
  ("appointment", "web_appointment_id", "INTEGER"),
  ("appointment", "is_new", "BOOLEAN NOT NULL DEFAULT 0"),
  ("service", "web_sent_version_id", "INTEGER"),
  ("shop_settings", "web_address", "TEXT"),
  ("shop_settings", "web_key", "TEXT"),
  ("shop_settings", "web_cursor", "TEXT"),
  ("shop_settings", "web_last_sync", "TEXT"),
  ("shop_settings", "web_last_error", "TEXT"),
];

/// Adds each column of [`NEW_COLUMNS`] that a table does not have yet, then
/// unique index on `appointment.web_appointment_id`. SQLite cannot add a
/// UNIQUE column, and schema runs before this on an old database, so index is
/// here (as in appointment_migration.rs). Changes nothing on a new or an
/// already migrated database.
pub(crate) fn migrate_web_sync(conn: &Connection) -> Result<()> {
  for (table, column, definition) in NEW_COLUMNS {
    if !has_column(conn, table, column)? {
      conn.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {definition};"
      ))?;
    }
  }
  conn.execute_batch(
    "CREATE UNIQUE INDEX IF NOT EXISTS idx_appointment_web_appointment
       ON appointment ( web_appointment_id );",
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::database_connection::prepare;
  use crate::crud_tables::{Appointment, Service};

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

  /// Database of a previous version (SS-266 shop settings) with a service,
  /// an appointment and a shop name.
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(include_str!("prev_schema_for_test.sql"))
      .unwrap();
    conn
      .execute_batch(
        "CREATE TABLE shop_settings (
           id INTEGER PRIMARY KEY CHECK (id = 1), shop_name TEXT, address TEXT);
         INSERT INTO shop_settings (id, shop_name) VALUES (1, 'Garage');
         INSERT INTO service (id, name) VALUES (1, 'Brakes');
         INSERT INTO appointment (id, appointment_number, date_taken, date_occurring)
           VALUES (1, 7, '2026-09-15', '2026-09-20');",
      )
      .unwrap();
    conn
  }

  #[test]
  fn adds_empty_web_columns_to_old_database() {
    let conn = old_database();
    prepare(&conn).unwrap();
    prepare(&conn).unwrap();

    let (sent, web_id, shop_name, address, cursor): (
      Option<i64>,
      Option<i64>,
      String,
      Option<String>,
      Option<String>,
    ) = conn
      .query_row(
        "SELECT service.web_sent_version_id, appointment.web_appointment_id,
           shop_settings.shop_name, shop_settings.web_address, shop_settings.web_cursor
         FROM service, appointment, shop_settings",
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
    assert_eq!((sent, web_id), (None, None));
    assert_eq!(
      (shop_name.as_str(), address, cursor),
      ("Garage", None, None)
    );

    // Crud structs still read rows by position.
    let service = conn
      .query_row("SELECT * FROM service WHERE id = 1", (), Service::from_row)
      .unwrap();
    assert_eq!(service.name, "Brakes");
    let appointment = conn
      .query_row(
        "SELECT * FROM appointment WHERE id = 1",
        (),
        Appointment::from_row,
      )
      .unwrap();
    assert_eq!((appointment.id, appointment.service_order_id), (1, None));
    // An old appointment is not new (SS-279).
    assert!(!appointment.is_new);
  }

  #[test]
  fn web_appointment_id_is_unique_on_old_and_new_database() {
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();
    let old = old_database();
    prepare(&old).unwrap();

    for conn in [&new, &old] {
      conn
        .execute_batch(
          "INSERT INTO appointment (id, date_taken, date_occurring, time_occurring)
             VALUES (2, '2026-09-15', '2026-09-20', '09:00'),
                    (3, '2026-09-15', '2026-09-20', '09:00');
           UPDATE appointment SET web_appointment_id = 40 WHERE id = 2;",
        )
        .unwrap();
      // Many empty ids are allowed, a second 40 is not.
      assert!(
        conn
          .execute(
            "UPDATE appointment SET web_appointment_id = 40 WHERE id = 3",
            ()
          )
          .is_err()
      );
    }
  }

  #[test]
  fn new_and_migrated_databases_have_same_column_order() {
    let migrated = old_database();
    prepare(&migrated).unwrap();
    let new = Connection::open_in_memory().unwrap();
    prepare(&new).unwrap();

    for table in ["appointment", "service", "shop_settings"] {
      assert_eq!(columns(&migrated, table), columns(&new, table), "{table}");
    }
    assert_eq!(
      columns(&new, "shop_settings"),
      [
        "id",
        "shop_name",
        "address",
        "web_address",
        "web_key",
        "web_cursor",
        "web_last_sync",
        "web_last_error"
      ]
    );
  }
}
