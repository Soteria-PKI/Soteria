use rusqlite::Connection;
use std::path::Path;

/// Handles the database connection for the backend.
pub fn connect_database(database_path: &Path) -> Result<(), String> {
  const TEST_DATA: &str = include_str!("../../../../db/data_test.sql");

  let conn: Connection = Connection::open(database_path).map_err(|e| e.to_string())?;
  // SS-278: a file with no table yet is new (schema not run); only it gets test data.
  let is_new: bool = conn
    .query_row(
      "SELECT COUNT(*) = 0 FROM sqlite_master WHERE type = 'table'",
      (),
      |row| row.get(0),
    )
    .map_err(|e| e.to_string())?;
  prepare(&conn).map_err(|e| e.to_string())?;

  if is_new {
    let _ = conn.execute_batch(TEST_DATA);
    // SS-266: test data comes after migration, so its lines get prices here.
    super::so_price_migration::fill_missing_line_prices(&conn).map_err(|e| e.to_string())?;
  }
  Ok(())
}

/// Runs the schema, then each migration in order. A new database and an old
/// one end with the same tables and column order.
pub(crate) fn prepare(conn: &Connection) -> rusqlite::Result<()> {
  conn.execute_batch(include_str!("../../../../db/soteria-schema.sql"))?;
  move_service_order_links(conn)?;
  add_service_order_status(conn)?;
  super::po_migration::migrate_purchase_orders(conn)?;
  super::service_migration::migrate_services(conn)?;
  super::appointment_migration::migrate_appointments(conn)?;
  super::junction_migration::migrate_junctions(conn)?;
  super::inventory_migration::migrate_inventory(conn)?;

  // SS-259: vendors and receiving.
  super::po_migration::rename_received_status(conn)?;
  super::po_migration::add_line_columns(conn)?;
  super::vendor_migration::migrate_vendors(conn)?;

  // SS-210: once, versions frozen with $0 assemblies.
  super::service_migration::refreeze_assembly_prices(conn)?;

  // SS-266: frozen prices of service order lines.
  super::so_price_migration::migrate_service_order_prices(conn)?;

  // Plan 011: web portal connection.
  super::web_sync_migration::migrate_web_sync(conn)?;
  Ok(())
}

/// Service orders used to hold a single `item_id`, `labour_id` and
/// `assembly_id`; they now use junction tables so an order can have several of
/// each. A database created before that change still has the old columns
/// (`CREATE TABLE IF NOT EXISTS` doesn't alter existing tables), so this
/// copies their values into the junction tables, then rebuilds the table
/// without them. The rebuild matters: the CRUD macro reads columns by
/// position, so leftover columns before `status_id` would be read as the
/// status. A link to an item, labour or assembly that no longer exists is
/// dropped. It does nothing on a new database.
fn move_service_order_links(conn: &Connection) -> rusqlite::Result<()> {
  let kinds: Vec<&str> = ["item", "labour", "assembly"]
    .into_iter()
    .filter(|kind| has_column(conn, "service_order", &format!("{kind}_id")).unwrap_or(false))
    .collect();
  if kinds.is_empty() {
    return Ok(());
  }
  let keep_status = has_column(conn, "service_order", "status_id")?;

  without_foreign_keys(conn, |conn| {
    for kind in &kinds {
      // Labour lines have no quantity; the others start at 1.
      let (quantity_column, quantity) = if *kind == "labour" {
        ("", "")
      } else {
        (", quantity", ", 1")
      };
      conn.execute_batch(&format!(
        "INSERT OR IGNORE INTO junc_service_order_{kind} (service_order_id, {kind}_id{quantity_column})
           SELECT id, {kind}_id{quantity} FROM service_order
           WHERE {kind}_id IN (SELECT id FROM {kind});"
      ))?;
    }

    // Same definition as in soteria-schema.sql. Keep the status if the table
    // already has one.
    let status = if keep_status { "status_id" } else { "1" };
    conn.execute_batch(&format!(
      "CREATE TABLE service_order_new (
         id                   INTEGER PRIMARY KEY  ,
         date_created         DATE NOT NULL    ,
         date_due             DATE     ,
         employee_id          INTEGER   ,
         customer_id          INTEGER   ,
         notes_receipt        TEXT     ,
         notes_internal       TEXT     ,
         status_id            INTEGER NOT NULL DEFAULT 1   ,
         FOREIGN KEY ( employee_id ) REFERENCES employee( id )  ,
         FOREIGN KEY ( customer_id ) REFERENCES customer( id )  ,
         FOREIGN KEY ( status_id ) REFERENCES so_status( id )
       );
       INSERT INTO service_order_new
         SELECT id, date_created, date_due, employee_id, customer_id, notes_receipt, notes_internal, {status}
         FROM service_order;
       DROP TABLE service_order;
       ALTER TABLE service_order_new RENAME TO service_order;"
    ))
  })
}

/// Service orders now have a status. A database created before that (but
/// after the junction tables) has no `status_id` column, so it is added with
/// every existing order set to "En attente" (1). Because it is added last, the
/// column order matches a new database, which the CRUD macro relies on.
fn add_service_order_status(conn: &Connection) -> rusqlite::Result<()> {
  if has_column(conn, "service_order", "status_id")? {
    return Ok(());
  }
  // SQLite refuses to add a REFERENCES column with a default while foreign
  // keys are on.
  without_foreign_keys(conn, |conn| {
    conn.execute_batch(
      "ALTER TABLE service_order ADD COLUMN status_id INTEGER NOT NULL DEFAULT 1 REFERENCES so_status( id );",
    )
  })
}

/// Runs `migrate` in a transaction with foreign keys off, then turns them back
/// on. rusqlite's bundled SQLite turns foreign keys on for every connection;
/// with them on, dropping `service_order` to rebuild it would also delete the
/// junction rows that point at it (ON DELETE CASCADE). SQLite ignores the
/// pragma inside a transaction, so it is set around it.
pub(crate) fn without_foreign_keys(
  conn: &Connection,
  migrate: impl FnOnce(&Connection) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
  conn.pragma_update(None, "foreign_keys", false)?;
  let result = (|| {
    let transaction = conn.unchecked_transaction()?;
    migrate(&transaction)?;
    transaction.commit()
  })();
  conn.pragma_update(None, "foreign_keys", true)?;
  result
}

pub(crate) fn has_column(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
  conn.query_row(
    "SELECT COUNT(*) > 0 FROM pragma_table_info(?1) WHERE name = ?2",
    (table, column),
    |row| row.get(0),
  )
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::crud_tables::ServiceOrder;

  /// A database from before the junction tables (single item/labour/assembly
  /// columns, no status) opened by the current app.
  #[test]
  fn upgrades_a_database_with_the_old_service_order_columns() {
    // Order 1 points at labour 6 (exists) and item 5 (deleted since).
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE service_order (
           id INTEGER PRIMARY KEY, date_created DATE NOT NULL, date_due DATE,
           employee_id INTEGER, customer_id INTEGER, notes_receipt TEXT, notes_internal TEXT,
           item_id INT, labour_id INT, assembly_id INT);
         INSERT INTO service_order VALUES (1, '2026-01-01', NULL, NULL, NULL, 'r', 'i', 5, 6, NULL);
         CREATE TABLE labour (id INTEGER PRIMARY KEY, sku TEXT, name TEXT NOT NULL, cost REAL, price REAL,
           duration INTEGER, discount_id INTEGER, tax_class_id INTEGER);
         INSERT INTO labour (id, name) VALUES (6, 'Labour');",
      )
      .unwrap();

    // What connect_database does, twice (two app starts).
    for _ in 0..2 {
      conn
        .execute_batch(include_str!("../../../../db/soteria-schema.sql"))
        .unwrap();
      move_service_order_links(&conn).unwrap();
      add_service_order_status(&conn).unwrap();
    }

    let order = conn
      .query_row(
        "SELECT * FROM service_order WHERE id = 1",
        (),
        ServiceOrder::from_row,
      )
      .unwrap();
    assert_eq!(order.status_id, 1);
    assert!(!has_column(&conn, "service_order", "item_id").unwrap());

    // The deleted item is dropped, the labour kept, and nothing was lost to
    // ON DELETE CASCADE when the table was rebuilt.
    let items: i64 = conn
      .query_row("SELECT COUNT(*) FROM junc_service_order_item", (), |r| {
        r.get(0)
      })
      .unwrap();
    assert_eq!(items, 0);
    let labour: i64 = conn
      .query_row("SELECT labour_id FROM junc_service_order_labour", (), |r| {
        r.get(0)
      })
      .unwrap();
    assert_eq!(labour, 6);

    // Foreign keys are back on afterwards.
    let fk: bool = conn
      .query_row("PRAGMA foreign_keys", (), |r| r.get(0))
      .unwrap();
    assert!(fk);
  }

  fn temp_database(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("soteria-{name}-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
  }

  fn count(conn: &Connection, table: &str) -> i64 {
    conn
      .query_row(&format!("SELECT COUNT(*) FROM {table}"), (), |r| r.get(0))
      .unwrap()
  }

  /// SS-278: a new database gets test data once; a second start keeps a
  /// changed test-data row.
  #[test]
  fn test_data_loads_only_into_a_new_database() {
    let path = temp_database("ss278-new");
    connect_database(&path).unwrap();
    let conn = Connection::open(&path).unwrap();
    assert!(count(&conn, "customer") > 0);
    conn
      .execute("UPDATE tag SET name = 'Changed' WHERE id = 1", ())
      .unwrap();

    connect_database(&path).unwrap();
    let name: String = conn
      .query_row("SELECT name FROM tag WHERE id = 1", (), |r| r.get(0))
      .unwrap();
    drop(conn);
    let _ = std::fs::remove_file(&path);
    assert_eq!(name, "Changed");
  }

  /// SS-278: a database with tables and one account (no test data) stays
  /// without test data after a start.
  #[test]
  fn test_data_skips_a_database_with_data() {
    let path = temp_database("ss278-old");
    let conn = Connection::open(&path).unwrap();
    prepare(&conn).unwrap();
    conn
      .execute(
        "INSERT INTO account (username_hash, password_hash, date_created) VALUES ('u', 'p', '2026-12-14')",
        (),
      )
      .unwrap();

    connect_database(&path).unwrap();
    let counts = (
      count(&conn, "account"),
      count(&conn, "tag"),
      count(&conn, "customer"),
    );
    drop(conn);
    let _ = std::fs::remove_file(&path);
    assert_eq!(counts, (1, 0, 0));
  }

  /// A database from the previous version (junction tables, no status).
  #[test]
  fn adds_the_status_to_a_database_without_one() {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(include_str!("prev_schema_for_test.sql"))
      .unwrap();
    conn
      .execute_batch(
        "INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01');
         INSERT INTO item (id, name) VALUES (1, 'Item');
         INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES (1, 1, 2);",
      )
      .unwrap();

    for _ in 0..2 {
      conn
        .execute_batch(include_str!("../../../../db/soteria-schema.sql"))
        .unwrap();
      move_service_order_links(&conn).unwrap();
      add_service_order_status(&conn).unwrap();
    }

    let order = conn
      .query_row(
        "SELECT * FROM service_order WHERE id = 1",
        (),
        ServiceOrder::from_row,
      )
      .unwrap();
    assert_eq!(order.status_id, 1);
    let lines: i64 = conn
      .query_row("SELECT COUNT(*) FROM junc_service_order_item", (), |r| {
        r.get(0)
      })
      .unwrap();
    assert_eq!(lines, 1);
    // Schema runs twice above; its seed adds no second row (SS-253).
    let versions: i64 = conn
      .query_row("SELECT COUNT(*) FROM database_version", (), |r| r.get(0))
      .unwrap();
    assert_eq!(versions, 1);
  }

  /// SS-258: recipe items that an old "En cours" or "Fini" assembly line took
  /// count as kits built and then taken by that line. Upgrade moves no stock
  /// and changes no row; a later return gives back kits.
  #[test]
  fn keeps_rows_and_stock_of_old_assembly_lines() {
    let conn = Connection::open_in_memory().unwrap();
    prepare(&conn).unwrap();
    // Item 1 at 6 after order 1 ("En cours") took 2 kits x 2 items.
    conn
      .execute_batch(
        "INSERT INTO item (id, name, quantity) VALUES (1, 'Pad', 6);
         INSERT INTO assembly (id, name, quantity) VALUES (1, 'Kit', 3);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (1, 1, 2);
         INSERT INTO service_order (id, date_created, status_id) VALUES
           (1, '2026-01-01', 2), (2, '2026-01-01', 3);
         INSERT INTO junc_service_order_assembly (service_order_id, assembly_id, quantity)
           VALUES (1, 1, 2), (2, 1, 1);",
      )
      .unwrap();
    let state = |conn: &Connection| -> (i64, i64, Vec<(i64, i64, i64)>) {
      let item = conn
        .query_row("SELECT quantity FROM item WHERE id = 1", (), |r| r.get(0))
        .unwrap();
      let kits = conn
        .query_row("SELECT quantity FROM assembly WHERE id = 1", (), |r| {
          r.get(0)
        })
        .unwrap();
      let mut statement = conn
        .prepare(
          "SELECT service_order_id, assembly_id, quantity
           FROM junc_service_order_assembly ORDER BY id",
        )
        .unwrap();
      let lines = statement
        .query_map((), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
      (item, kits, lines)
    };
    let before = state(&conn);

    prepare(&conn).unwrap();
    prepare(&conn).unwrap();
    assert_eq!(state(&conn), before);
    assert_eq!(before, (6, 3, vec![(1, 1, 2), (2, 1, 1)]));
  }
}
