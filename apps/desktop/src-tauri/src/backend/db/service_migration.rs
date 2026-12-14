//! Services moved from single `item_id`, `labour_id` and `assembly_id` columns
//! to junction tables with quantities, and got a status and frozen versions.
//! A database made before that change still has old columns, because
//! `CREATE TABLE IF NOT EXISTS` does not alter an existing table.

use super::database_connection::{has_column, without_foreign_keys};
use super::tables::complete_assembly::price_sql;
use rusqlite::{Connection, Result};

/// Status ids from `service_status` (created by schema).
pub(crate) const STATUS_PUBLISHED: i64 = 2;
pub(crate) const STATUS_VERSION: i64 = 4;

/// Line tables of a service, with column of line target.
pub(crate) const LINE_KINDS: [&str; 3] = ["labour", "item", "assembly"];

/// Upgrades a database with old `service` columns: copies each link into its
/// junction table (quantity 1), rebuilds `service` without old columns, makes
/// each service published with a frozen v1, and points appointments to v1.
/// Links to rows that no longer exist are dropped. A database migrated before
/// `published_on` existed gets that column, with date of migration on each
/// version. Does nothing on a new or an already migrated database.
pub(crate) fn migrate_services(conn: &Connection) -> Result<()> {
  let mut old_kinds = Vec::new();
  for kind in LINE_KINDS {
    if has_column(conn, "service", &format!("{kind}_id"))? {
      old_kinds.push(kind);
    }
  }
  if old_kinds.is_empty() {
    return add_published_on(conn);
  }

  without_foreign_keys(conn, |conn| {
    for kind in &old_kinds {
      conn.execute_batch(&format!(
        "INSERT OR IGNORE INTO junc_service_{kind} (service_id, {kind}_id, quantity)
           SELECT id, {kind}_id, 1 FROM service
           WHERE {kind}_id IN (SELECT id FROM {kind});"
      ))?;
    }

    // Same definition as in soteria-schema.sql. Column order matters: CRUD
    // macro reads columns by position.
    conn.execute_batch(&format!(
      "CREATE TABLE service_new (
         id                   INTEGER PRIMARY KEY  ,
         name                 TEXT NOT NULL    ,
         description          TEXT     ,
         category_id          INT     ,
         employee_id          INT     ,
         status_id            INTEGER NOT NULL DEFAULT 1   ,
         price                REAL     ,
         notes_internal       TEXT     ,
         version_of           INTEGER   ,
         version_number       INTEGER   ,
         published_on         DATE     ,
         FOREIGN KEY ( category_id ) REFERENCES category( id )  ,
         FOREIGN KEY ( employee_id ) REFERENCES employee( id )  ,
         FOREIGN KEY ( status_id ) REFERENCES service_status( id )  ,
         FOREIGN KEY ( version_of ) REFERENCES service( id )
       );
       INSERT INTO service_new (id, name, description, category_id, employee_id, status_id)
         SELECT id, name, description, category_id, employee_id, {STATUS_PUBLISHED} FROM service;
       DROP TABLE service;
       ALTER TABLE service_new RENAME TO service;"
    ))?;

    let ids: Vec<i64> = conn
      .prepare("SELECT id FROM service ORDER BY id")?
      .query_map([], |row| row.get(0))?
      .collect::<Result<_>>()?;
    for id in ids {
      let version = freeze_version(conn, id)?;
      conn.execute(
        "UPDATE appointment SET service_id = ?1 WHERE service_id = ?2",
        (version, id),
      )?;
    }

    // Foreign keys are off during rebuild, so old links to deleted rows would
    // stay hidden. Clear them, then check that no broken link is left.
    conn.execute_batch(
      "UPDATE service SET category_id = NULL
         WHERE category_id NOT IN (SELECT id FROM category);
       UPDATE service SET employee_id = NULL
         WHERE employee_id NOT IN (SELECT id FROM employee);
       UPDATE appointment SET service_id = NULL
         WHERE service_id NOT IN (SELECT id FROM service);",
    )?;
    let broken: i64 = conn.query_row(
      "SELECT COUNT(*) FROM pragma_foreign_key_check('service')",
      (),
      |row| row.get(0),
    )?;
    if broken > 0 {
      return Err(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
        Some(format!("{broken} broken service links after migration")),
      ));
    }
    Ok(())
  })
}

/// Adds `published_on` (last column, as in schema) to a database that has
/// service versions without it, and dates each existing version today.
fn add_published_on(conn: &Connection) -> Result<()> {
  if has_column(conn, "service", "published_on")? {
    return Ok(());
  }
  conn.execute_batch(&format!(
    "ALTER TABLE service ADD COLUMN published_on DATE;
     UPDATE service SET published_on = date('now', 'localtime')
       WHERE status_id = {STATUS_VERSION};"
  ))
}

/// Copies working copy `service_id` and its lines into a new version row
/// (status `version`, next `version_number`, today as `published_on`). Each
/// line gets current price of its labour, item or assembly (effective price of
/// an assembly, see `complete_assembly`). Internal notes stay
/// on working copy only. Version `price` is
/// manual price of working copy, or else sum of unit price × quantity. Returns
/// id of new version.
pub(crate) fn freeze_version(conn: &Connection, service_id: i64) -> Result<i64> {
  conn.execute(
    &format!(
      "INSERT INTO service (name, description, category_id, employee_id, status_id, price,
                            notes_internal, version_of, version_number, published_on)
         SELECT name, description, category_id, employee_id, {STATUS_VERSION}, price,
                NULL, id,
                (SELECT COALESCE(MAX(version_number), 0) + 1 FROM service WHERE version_of = ?1),
                date('now', 'localtime')
         FROM service WHERE id = ?1"
    ),
    (service_id,),
  )?;
  let version = conn.last_insert_rowid();

  for kind in LINE_KINDS {
    let price = price_sql(kind, "target");
    conn.execute(
      &format!(
        "INSERT INTO junc_service_{kind} (service_id, {kind}_id, quantity, unit_price)
           SELECT ?1, line.{kind}_id, line.quantity, COALESCE({price}, 0)
           FROM junc_service_{kind} AS line
           JOIN {kind} AS target ON target.id = line.{kind}_id
           WHERE line.service_id = ?2"
      ),
      (version, service_id),
    )?;
  }

  conn.execute(
    &format!("UPDATE service SET price = COALESCE(price, {LINES_TOTAL_SQL}) WHERE id = ?1"),
    (version,),
  )?;
  Ok(version)
}

/// SQL value: sum of frozen unit price × quantity of all lines of version `?1`.
const LINES_TOTAL_SQL: &str = "(SELECT COALESCE(SUM(unit_price * quantity), 0) FROM (
  SELECT unit_price, quantity FROM junc_service_labour WHERE service_id = ?1
  UNION ALL SELECT unit_price, quantity FROM junc_service_item WHERE service_id = ?1
  UNION ALL SELECT unit_price, quantity FROM junc_service_assembly WHERE service_id = ?1))";

/// `database_version` after [`refreeze_assembly_prices`] ran once.
pub(crate) const VERSION_ASSEMBLY_PRICES: i64 = 2;

/// Before SS-210, a version froze an assembly without manual price at $0, so
/// its service showed unpublished changes. Once per database (`database_version`
/// below 2), sets those lines to calculated price of their assembly now, and a
/// version without manual price to its new line total. Returns number of
/// changed lines.
pub(crate) fn refreeze_assembly_prices(conn: &Connection) -> Result<usize> {
  let version: i64 = conn.query_row(
    "SELECT COALESCE(MAX(version), 0) FROM database_version",
    (),
    |row| row.get(0),
  )?;
  if version >= VERSION_ASSEMBLY_PRICES {
    return Ok(0);
  }

  let transaction = conn.unchecked_transaction()?;
  // No manual price, so effective price = calculated price, above 0 now.
  let price = price_sql("assembly", "target");
  let priced_now =
    format!("SELECT target.id FROM assembly AS target WHERE target.price IS NULL AND {price} > 0");
  let versions: Vec<i64> = transaction
    .prepare(&format!(
      "SELECT DISTINCT service_id FROM junc_service_assembly
       WHERE unit_price = 0 AND assembly_id IN ({priced_now})
         AND service_id IN (SELECT id FROM service WHERE status_id = {STATUS_VERSION})"
    ))?
    .query_map([], |row| row.get(0))?
    .collect::<Result<_>>()?;

  let mut changed = 0;
  for id in versions {
    // A version keeps only its final price: equal to its line total (within
    // half a cent) means it had no manual price.
    let no_manual_price: bool = transaction.query_row(
      &format!(
        "SELECT ABS(COALESCE(price, 0) - {LINES_TOTAL_SQL}) < 0.005 FROM service WHERE id = ?1"
      ),
      (id,),
      |row| row.get(0),
    )?;
    changed += transaction.execute(
      &format!(
        "UPDATE junc_service_assembly
         SET unit_price = (SELECT {price} FROM assembly AS target
                           WHERE target.id = junc_service_assembly.assembly_id)
         WHERE service_id = ?1 AND unit_price = 0 AND assembly_id IN ({priced_now})"
      ),
      (id,),
    )?;
    if no_manual_price {
      transaction.execute(
        &format!("UPDATE service SET price = {LINES_TOTAL_SQL} WHERE id = ?1"),
        (id,),
      )?;
    }
  }

  transaction.execute(
    "UPDATE database_version SET version = ?1",
    (VERSION_ASSEMBLY_PRICES,),
  )?;
  transaction.commit()?;
  Ok(changed)
}

#[cfg(test)]
mod tests {
  use super::*;

  const SCHEMA: &str = include_str!("../../../../db/soteria-schema.sql");

  /// Database from before this change: old `service` columns, with
  /// service 1 linked to labour 1, item 1 and assembly 1, and service 2
  /// linked to item 9 (deleted since).
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE service (
           id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT, category_id INT,
           employee_id INT, item_id INT, assembly_id INT, labour_id INT);",
      )
      .unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    // Old databases got broken links while foreign keys were off.
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    conn
      .execute_batch(
        "INSERT INTO labour (id, name, price, duration) VALUES (1, 'Brake labour', 95.0, 90);
         INSERT INTO item (id, name, price, quantity) VALUES (1, 'Brake pads', 89.99, 10);
         INSERT INTO assembly (id, name, price) VALUES (1, 'Brake kit', 299.99);
         INSERT INTO service (id, name, category_id, item_id, assembly_id, labour_id)
           VALUES (1, 'Brake service', NULL, 1, 1, 1), (2, 'Old service', 99, 9, NULL, NULL);
         INSERT INTO customer (id, date_created, name) VALUES (1, '2026-01-01', 'Jean');
         INSERT INTO appointment (id, date_taken, date_occurring, service_id, customer_id, time_occurring)
           VALUES (1, '2026-09-15', '2026-09-20', 1, 1, '09:00'), (2, '2026-09-15', '2026-09-21', 7, 1, '10:00');",
      )
      .unwrap();
    conn.pragma_update(None, "foreign_keys", true).unwrap();
    conn
  }

  fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, (), |row| row.get(0)).unwrap()
  }

  #[test]
  fn upgrades_old_columns_to_lines_and_v1() {
    let conn = old_database();
    // Two app starts.
    migrate_services(&conn).unwrap();
    migrate_services(&conn).unwrap();

    assert!(!has_column(&conn, "service", "item_id").unwrap());
    // Two working copies, two versions.
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM service"), 4);
    assert_eq!(
      count(&conn, "SELECT status_id FROM service WHERE id = 1"),
      STATUS_PUBLISHED
    );

    let (version, number, price): (i64, i64, f64) = conn
      .query_row(
        "SELECT id, version_number, price FROM service WHERE version_of = 1",
        (),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
      )
      .unwrap();
    assert_eq!(number, 1);
    assert!((price - 484.98).abs() < 1e-9);

    // Working copy lines have no unit price; version lines have one.
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_service_item WHERE service_id = 1 AND unit_price IS NULL"
      ),
      1
    );
    let unit: f64 = conn
      .query_row(
        "SELECT unit_price FROM junc_service_labour WHERE service_id = ?1",
        (version,),
        |row| row.get(0),
      )
      .unwrap();
    assert!((unit - 95.0).abs() < 1e-9);

    // Link to deleted item 9 is dropped; appointment points to v1.
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_service_item WHERE service_id = 2"
      ),
      0
    );
    assert_eq!(
      count(&conn, "SELECT service_id FROM appointment WHERE id = 1"),
      version
    );
    // Links to deleted category 99 and deleted service 7 are cleared.
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM service WHERE id = 2 AND category_id IS NULL"
      ),
      1
    );
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM appointment WHERE id = 2 AND service_id IS NULL"
      ),
      1
    );
    // Foreign keys are on again.
    assert_eq!(count(&conn, "PRAGMA foreign_keys"), 1);
  }

  #[test]
  fn leaves_new_database_unchanged() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    migrate_services(&conn).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM service"), 20);
    assert_eq!(
      count(&conn, "SELECT service_id FROM appointment WHERE id = 1"),
      6
    );
  }

  #[test]
  fn adds_published_on_to_a_database_migrated_before_it() {
    // Shape after first migration: lines and versions, no published_on.
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE service (
           id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT, category_id INT,
           employee_id INT, status_id INTEGER NOT NULL DEFAULT 1, price REAL,
           notes_internal TEXT, version_of INTEGER, version_number INTEGER);
         INSERT INTO service (id, name, status_id) VALUES (1, 'Brake service', 2);
         INSERT INTO service (id, name, status_id, price, version_of, version_number)
           VALUES (2, 'Brake service', 4, 95.0, 1, 1);",
      )
      .unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    migrate_services(&conn).unwrap();
    migrate_services(&conn).unwrap();

    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM service WHERE id = 2 AND published_on IS NOT NULL"
      ),
      1
    );
    // Working copy has no date; column is last, as in schema.
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM service WHERE id = 1 AND published_on IS NULL"
      ),
      1
    );
    assert_eq!(
      count(
        &conn,
        "SELECT cid FROM pragma_table_info('service') WHERE name = 'published_on'"
      ),
      10
    );
  }

  #[test]
  fn next_freeze_takes_manual_price_and_next_number() {
    let conn = old_database();
    migrate_services(&conn).unwrap();
    conn
      .execute("UPDATE service SET price = 450.0 WHERE id = 1", ())
      .unwrap();
    let v2 = freeze_version(&conn, 1).unwrap();
    let (number, price): (i64, f64) = conn
      .query_row(
        "SELECT version_number, price FROM service WHERE id = ?1",
        (v2,),
        |row| Ok((row.get(0)?, row.get(1)?)),
      )
      .unwrap();
    assert_eq!(number, 2);
    assert!((price - 450.0).abs() < 1e-9);
  }

  /// SS-210: an old $0 kit line gets calculated price of its kit; a version
  /// with a manual price keeps its final price. Runs once only.
  #[test]
  fn refreeze_keeps_manual_price_of_version() {
    let conn = old_database();
    migrate_services(&conn).unwrap();
    // Kit 1 without manual price: 2 × brake pads at 89.99.
    conn
      .execute_batch(
        "UPDATE assembly SET price = NULL WHERE id = 1;
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES (1, 1, 2);",
      )
      .unwrap();
    let version = count(&conn, "SELECT id FROM service WHERE version_of = 1");
    conn
      .execute_batch(&format!(
        "UPDATE junc_service_assembly SET unit_price = 0 WHERE service_id = {version};
         UPDATE service SET price = 450.0 WHERE id = {version};"
      ))
      .unwrap();
    let frozen = |conn: &Connection| -> (f64, f64) {
      conn
        .query_row(
          "SELECT line.unit_price, service.price
           FROM junc_service_assembly AS line JOIN service ON service.id = line.service_id
           WHERE line.service_id = ?1",
          (version,),
          |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    };

    assert_eq!(refreeze_assembly_prices(&conn).unwrap(), 1);
    let (unit_price, final_price) = frozen(&conn);
    assert!((unit_price - 179.98).abs() < 1e-9);
    assert!((final_price - 450.0).abs() < 1e-9);

    // Second start: same $0 state again, nothing changes.
    conn
      .execute(
        "UPDATE junc_service_assembly SET unit_price = 0 WHERE service_id = ?1",
        (version,),
      )
      .unwrap();
    assert_eq!(refreeze_assembly_prices(&conn).unwrap(), 0);
    assert_eq!(frozen(&conn), (0.0, final_price));
  }

  /// A new database is marked at first start, before its data.
  #[test]
  fn refreeze_leaves_new_database_unchanged() {
    let conn = Connection::open_in_memory().unwrap();
    crate::backend::db::database_connection::prepare(&conn).unwrap();
    assert_eq!(
      count(&conn, "SELECT version FROM database_version"),
      VERSION_ASSEMBLY_PRICES
    );
    conn
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    assert_eq!(refreeze_assembly_prices(&conn).unwrap(), 0);
  }
}
