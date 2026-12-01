use rusqlite::Connection;
use std::path::Path;

/// Handles the database connection for the backend.
pub fn connect_database(database_path: &Path) -> Result<(), String> {
  const SCHEMA: &str = include_str!("../../../../db/soteria-schema.sql");
  const TEST_DATA: &str = include_str!("../../../../db/data_test.sql");

  let conn: Connection = Connection::open(database_path).map_err(|e| e.to_string())?;
  conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
  move_service_order_links(&conn).map_err(|e| e.to_string())?;

  let command = conn.execute("SELECT version FROM sale WHERE id = 1", ());
  if command.is_err() {
    let _ = conn.execute_batch(TEST_DATA);
  }
  Ok(())
}

/// Service orders used to hold a single `item_id`, `labour_id` and
/// `assembly_id`; they now use junction tables so an order can have several of
/// each. A database created before that change still has the old columns
/// (`CREATE TABLE IF NOT EXISTS` doesn't alter existing tables), so this
/// copies their values into the junction tables and clears them, which makes
/// it run only once per value. It does nothing on a new database.
fn move_service_order_links(conn: &Connection) -> rusqlite::Result<()> {
  for kind in ["item", "labour", "assembly"] {
    let has_column: bool = conn.query_row(
      "SELECT COUNT(*) > 0 FROM pragma_table_info('service_order') WHERE name = ?1",
      (format!("{kind}_id"),),
      |row| row.get(0),
    )?;
    if !has_column {
      continue;
    }
    conn.execute_batch(&format!(
      "BEGIN;
       INSERT OR IGNORE INTO junc_service_order_{kind} (service_order_id, {kind}_id, quantity)
         SELECT id, {kind}_id, 1 FROM service_order WHERE {kind}_id IS NOT NULL;
       UPDATE service_order SET {kind}_id = NULL WHERE {kind}_id IS NOT NULL;
       COMMIT;"
    ))?;
  }
  Ok(())
}
