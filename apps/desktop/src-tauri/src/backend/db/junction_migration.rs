//! Junction tables and `database_version` got an `id` column, so the CRUD
//! macro can serve them (SS-253). Their old two-column key became a UNIQUE
//! rule. A database made before that change still has old tables, because
//! `CREATE TABLE IF NOT EXISTS` does not alter an existing table.

use super::database_connection::{has_column, without_foreign_keys};
use rusqlite::{Connection, Error, Result};

const SCHEMA: &str = include_str!("../../../../db/soteria-schema.sql");

/// Tables that got an `id` column in SS-253.
const TABLES: [&str; 14] = [
  "junc_assembly_tag",
  "junc_labour_tag",
  "junc_item_box_tag",
  "junc_item_tag",
  "junc_assembly_item",
  "junc_purchase_order_item",
  "junc_purchase_order_item_box",
  "junc_service_labour",
  "junc_service_item",
  "junc_service_assembly",
  "junc_service_order_item",
  "junc_service_order_labour",
  "junc_service_order_assembly",
  "database_version",
];

/// Rebuilds each table of [`TABLES`] that has no `id` column: new table from
/// its definition in soteria-schema.sql, copy of rows (columns in both
/// tables), drop, rename.
/// `database_version` keeps one row (highest version). Does nothing on a new
/// or an already migrated database.
pub(crate) fn migrate_junctions(conn: &Connection) -> Result<()> {
  let mut old = Vec::new();
  for table in TABLES {
    if table_exists(conn, table)? && !has_column(conn, table, "id")? {
      old.push(table);
    }
  }
  if old.is_empty() {
    return Ok(());
  }

  without_foreign_keys(conn, |conn| {
    for table in &old {
      conn.execute_batch(&new_table(table)?)?;
      // Only columns in both tables: a branch can have a column that the
      // other branch does not have yet (labour quantity of SS-246).
      let new_columns = column_names(conn, &format!("{table}_new"))?;
      let columns = column_names(conn, table)?
        .into_iter()
        .filter(|c| new_columns.contains(c))
        .collect::<Vec<_>>()
        .join(", ");
      if *table == "database_version" {
        // Old seed added a row at each start: keep one.
        conn.execute_batch(
          "INSERT INTO database_version_new (id, version)
             SELECT 1, MAX(version) FROM database_version HAVING COUNT(*) > 0;",
        )?;
      } else {
        conn.execute_batch(&format!(
          "INSERT INTO {table}_new ({columns}) SELECT {columns} FROM {table};"
        ))?;
      }
      conn.execute_batch(&format!(
        "DROP TABLE {table}; ALTER TABLE {table}_new RENAME TO {table};"
      ))?;
    }
    Ok(())
  })
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
  conn.query_row(
    "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
    (table,),
    |row| row.get(0),
  )
}

fn column_names(conn: &Connection, table: &str) -> Result<Vec<String>> {
  let mut statement = conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?;
  statement.query_map((table,), |row| row.get(0))?.collect()
}

/// `CREATE TABLE <table>_new (...)` with the column list of `table` in
/// soteria-schema.sql, so schema file stays only definition.
fn new_table(table: &str) -> Result<String> {
  const CREATE: &str = "CREATE TABLE IF NOT EXISTS";
  let missing = || Error::InvalidParameterName(format!("{table} not in soteria-schema.sql"));
  let mut from = 0;
  while let Some(found) = SCHEMA[from..].find(CREATE) {
    let rest = &SCHEMA[from + found + CREATE.len()..];
    let name: String = rest
      .trim_start()
      .chars()
      .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
      .collect();
    from += found + CREATE.len();
    if name != table {
      continue;
    }
    let open = rest.find('(').ok_or_else(missing)?;
    let mut depth = 0;
    for (i, c) in rest[open..].char_indices() {
      match c {
        '(' => depth += 1,
        ')' => {
          depth -= 1;
          if depth == 0 {
            return Ok(format!(
              "CREATE TABLE {table}_new {};",
              &rest[open..=open + i]
            ));
          }
        }
        _ => {}
      }
    }
    return Err(missing());
  }
  Err(missing())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, (), |row| row.get(0)).unwrap()
  }

  /// Old shape of 3 tables (no `id`, two-column key), schema, then rows.
  fn old_database() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE junc_service_order_item (
           service_order_id INTEGER NOT NULL, item_id INTEGER NOT NULL,
           quantity INTEGER NOT NULL DEFAULT 1,
           CONSTRAINT pk_junc_service_order_item PRIMARY KEY (service_order_id, item_id));
         CREATE TABLE junc_item_tag (
           tag_id INT, item_id INT, CONSTRAINT pk_item_tag UNIQUE (tag_id, item_id));
         CREATE TABLE database_version (version INT NOT NULL);
         INSERT INTO database_version (version) VALUES (1), (1), (2);",
      )
      .unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
      .execute_batch(
        "INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01'), (2, '2026-01-02');
         INSERT INTO item (id, name) VALUES (1, 'A'), (2, 'B');
         INSERT INTO tag (id, name) VALUES (1, 'T');
         INSERT INTO junc_service_order_item (service_order_id, item_id, quantity)
           VALUES (1, 1, 2), (2, 2, 5);
         INSERT INTO junc_item_tag (tag_id, item_id) VALUES (1, 2);",
      )
      .unwrap();
    conn
  }

  #[test]
  fn old_database_gets_ids_and_keeps_rows() {
    let conn = old_database();
    migrate_junctions(&conn).unwrap();
    migrate_junctions(&conn).unwrap();

    for table in TABLES {
      assert!(has_column(&conn, table, "id").unwrap(), "{table} has no id");
    }
    assert_eq!(
      count(
        &conn,
        "SELECT SUM(quantity) FROM junc_service_order_item WHERE id IN (1, 2)"
      ),
      7
    );
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_item_tag WHERE tag_id = 1 AND item_id = 2"
      ),
      1
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM database_version"), 1);
    assert_eq!(
      count(&conn, "SELECT version FROM database_version WHERE id = 1"),
      2
    );
    // Old key is still unique, and foreign keys are on again.
    let duplicate = conn.execute(
      "INSERT INTO junc_service_order_item (service_order_id, item_id, quantity) VALUES (1, 1, 9)",
      (),
    );
    assert!(duplicate.unwrap_err().to_string().contains("UNIQUE"));
    assert_eq!(count(&conn, "PRAGMA foreign_keys"), 1);
  }

  /// Old table with a column that the new definition does not have.
  #[test]
  fn copies_only_columns_in_both_tables() {
    let conn = Connection::open_in_memory().unwrap();
    conn
      .execute_batch(
        "CREATE TABLE junc_item_tag (tag_id INT, item_id INT, note TEXT,
           CONSTRAINT pk_item_tag UNIQUE (tag_id, item_id));
         INSERT INTO junc_item_tag VALUES (1, 2, 'x');",
      )
      .unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    migrate_junctions(&conn).unwrap();

    assert!(!has_column(&conn, "junc_item_tag", "note").unwrap());
    assert_eq!(
      count(
        &conn,
        "SELECT COUNT(*) FROM junc_item_tag WHERE tag_id = 1 AND item_id = 2"
      ),
      1
    );
  }

  #[test]
  fn leaves_new_database_unchanged() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    let before = count(
      &conn,
      "SELECT COUNT(*) FROM sqlite_master WHERE sql LIKE '%\\_new%' ESCAPE '\\'",
    );
    let tag_sql: String = conn
      .query_row(
        "SELECT sql FROM sqlite_master WHERE name = 'junc_item_tag'",
        (),
        |r| r.get(0),
      )
      .unwrap();
    migrate_junctions(&conn).unwrap();
    let after_sql: String = conn
      .query_row(
        "SELECT sql FROM sqlite_master WHERE name = 'junc_item_tag'",
        (),
        |r| r.get(0),
      )
      .unwrap();
    assert_eq!(tag_sql, after_sql);
    assert_eq!(before, 0);
  }

  #[test]
  fn finds_each_table_definition_in_schema() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    for table in TABLES {
      conn.execute_batch(&new_table(table).unwrap()).unwrap();
      assert!(has_column(&conn, &format!("{table}_new"), "id").unwrap());
    }
    assert!(new_table("no_such_table").is_err());
  }
}
