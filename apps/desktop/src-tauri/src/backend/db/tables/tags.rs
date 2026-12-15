//! Tags of items, boxes, labour and assemblies (SS-262). A tag name is
//! unique without regard to case and end spaces ("brakes" = " Brakes").
//! `read_tags` reads all tags with their links; only `set_tags` writes tags
//! and links (type change of a record moves its links, `inventory.rs`).

use super::archive::refuse_archived;
use super::complete_service::{in_transaction, open, sql};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;

/// Owner tables of tags. Links of `<table>` are in `junc_<table>_tag`.
const OWNER_TABLES: [&str; 4] = ["item", "item_box", "labour", "assembly"];

/// Record that owns tags, with its id: `{ item: 3 }`, `{ itemBox: 3 }`,
/// `{ labour: 3 }` or `{ assembly: 3 }`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum TagOwner {
  Item(i64),
  ItemBox(i64),
  Labour(i64),
  Assembly(i64),
}

impl TagOwner {
  /// Owner table and owner id.
  fn table(self) -> (&'static str, i64) {
    match self {
      TagOwner::Item(id) => ("item", id),
      TagOwner::ItemBox(id) => ("item_box", id),
      TagOwner::Labour(id) => ("labour", id),
      TagOwner::Assembly(id) => ("assembly", id),
    }
  }
}

/// A tag with ids of records that have it, per record type.
#[derive(Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TagWithLinks {
  id: i64,
  /// Without end spaces.
  name: String,
  items: Vec<i64>,
  item_boxes: Vec<i64>,
  labour: Vec<i64>,
  assemblies: Vec<i64>,
}

impl TagWithLinks {
  fn links_of(&mut self, table: &str) -> &mut Vec<i64> {
    match table {
      "item" => &mut self.items,
      "item_box" => &mut self.item_boxes,
      "labour" => &mut self.labour,
      _ => &mut self.assemblies,
    }
  }
}

/// All tags with a name, by name (case does not count). Owner ids of each
/// type are in id order.
#[tauri::command]
pub(crate) fn read_tags() -> Result<Vec<TagWithLinks>, String> {
  sql(read(&open()?))
}

fn read(connection: &Connection) -> rusqlite::Result<Vec<TagWithLinks>> {
  let mut statement = connection.prepare("SELECT id, name FROM tag WHERE name IS NOT NULL")?;
  let mut tags = statement
    .query_map((), |row| {
      Ok(TagWithLinks {
        id: row.get(0)?,
        name: row.get::<_, String>(1)?.trim().to_string(),
        ..Default::default()
      })
    })?
    .collect::<rusqlite::Result<Vec<_>>>()?;
  tags.retain(|tag| !tag.name.is_empty());

  let index: HashMap<i64, usize> = tags
    .iter()
    .enumerate()
    .map(|(position, tag)| (tag.id, position))
    .collect();
  for table in OWNER_TABLES {
    let mut links = connection.prepare(&format!(
      "SELECT link.tag_id, link.{table}_id FROM {}
       WHERE link.tag_id IS NOT NULL ORDER BY link.{table}_id",
      live_links(table)
    ))?;
    let rows = links.query_map((), |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    for row in rows {
      let (tag_id, owner_id) = row?;
      if let Some(&position) = index.get(&tag_id) {
        tags[position].links_of(table).push(owner_id);
      }
    }
  }
  tags.sort_by_key(|tag| tag.name.to_lowercase());
  Ok(tags)
}

/// Gives `owner` the tags `names`, in one transaction: a name that matches
/// a tag (case and end spaces do not count) links that tag, another name
/// makes a new tag. Then deletes tags that no record has. Blank names are
/// ignored; an empty list removes all tags of `owner`. Refused for an
/// unknown owner.
#[tauri::command]
pub(crate) fn set_tags(owner: TagOwner, names: Vec<String>) -> Result<(), String> {
  in_transaction(|connection| replace(connection, owner, &names))
}

/// Trimmed names without blank ones; a name in another case only once, in
/// its first spelling.
fn clean_names(names: &[String]) -> Vec<String> {
  let mut seen = HashSet::new();
  names
    .iter()
    .map(|name| name.trim())
    .filter(|name| !name.is_empty() && seen.insert(name.to_lowercase()))
    .map(String::from)
    .collect()
}

fn replace(connection: &Connection, owner: TagOwner, names: &[String]) -> Result<(), String> {
  let (table, id) = owner.table();
  let exists: bool = sql(connection.query_row(
    &format!("SELECT COUNT(*) > 0 FROM {table} WHERE id = ?1"),
    (id,),
    |row| row.get(0),
  ))?;
  if !exists {
    return Err(format!("{table} {id} not found"));
  }
  refuse_archived(connection, table, id)?;

  // Lowest id wins if old rows have one name 2 times.
  let mut known: HashMap<String, i64> = HashMap::new();
  for tag in sql(read(connection))? {
    let entry = known.entry(tag.name.to_lowercase()).or_insert(tag.id);
    *entry = (*entry).min(tag.id);
  }

  sql(connection.execute(
    &format!("DELETE FROM junc_{table}_tag WHERE {table}_id = ?1"),
    (id,),
  ))?;
  for name in clean_names(names) {
    let tag_id = match known.get(&name.to_lowercase()) {
      Some(&tag_id) => tag_id,
      None => {
        sql(connection.execute("INSERT INTO tag (name) VALUES (?1)", (&name,)))?;
        connection.last_insert_rowid()
      }
    };
    sql(connection.execute(
      &format!("INSERT INTO junc_{table}_tag (tag_id, {table}_id) VALUES (?1, ?2)"),
      (tag_id, id),
    ))?;
  }
  sql(delete_unused(connection))?;
  Ok(())
}

/// Links of `table` (as `link`) whose owner record exists; a link with a
/// NULL or deleted owner does not count, in `read` and `delete_unused`.
fn live_links(table: &str) -> String {
  format!("junc_{table}_tag AS link JOIN {table} AS owner ON owner.id = link.{table}_id")
}

/// Deletes tags without a live link, with their other links (NULL or
/// deleted owner). Returns the number of deleted tags.
pub(crate) fn delete_unused(connection: &Connection) -> rusqlite::Result<usize> {
  let unused = OWNER_TABLES
    .map(|table| {
      format!(
        "NOT EXISTS (SELECT 1 FROM {} WHERE link.tag_id = tag.id)",
        live_links(table)
      )
    })
    .join(" AND ");
  // Foreign keys refuse to delete a tag that a link row still names.
  for table in OWNER_TABLES {
    connection.execute(
      &format!("DELETE FROM junc_{table}_tag WHERE tag_id IN (SELECT id FROM tag WHERE {unused})"),
      (),
    )?;
  }
  connection.execute(&format!("DELETE FROM tag WHERE {unused}"), ())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::tables::crud_tables::ItemBox;
  use crate::backend::db::tables::inventory::{InventoryType, NewInventoryRecord, change_type};

  /// Tags 1 Brakes, 2 Engine, 3 blank; item 1 has Brakes and Engine, box 1
  /// has Brakes; item 2, labour 1 and assembly 1 have none. Foreign keys on,
  /// as `open`.
  fn database() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .pragma_update(None, "foreign_keys", true)
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(
        "INSERT INTO tag (id, name) VALUES (1, 'Brakes'), (2, 'Engine'), (3, '  ');
         INSERT INTO item (id, sku, name, quantity) VALUES (1, 'I1', 'Pad', 0), (2, 'I2', 'Clip', 0);
         INSERT INTO item_box (id, sku, name) VALUES (1, 'B1', 'Pad box');
         INSERT INTO labour (id, sku, name) VALUES (1, 'L1', 'Fit');
         INSERT INTO assembly (id, sku, name) VALUES (1, 'A1', 'Kit');
         INSERT INTO junc_item_tag (tag_id, item_id) VALUES (1, 1), (2, 1), (3, 1);
         INSERT INTO junc_item_box_tag (tag_id, item_box_id) VALUES (1, 1);",
      )
      .unwrap();
    connection
  }

  /// Runs `set_tags` work on `connection`: kept only on success.
  fn set(connection: &Connection, owner: TagOwner, names: &[&str]) -> Result<(), String> {
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    let transaction = connection.unchecked_transaction().unwrap();
    let result = replace(&transaction, owner, &names);
    if result.is_ok() {
      transaction.commit().unwrap();
    }
    result
  }

  /// Names of all tags, by id.
  fn tag_names(connection: &Connection) -> Vec<String> {
    let mut statement = connection
      .prepare("SELECT COALESCE(name, '') FROM tag ORDER BY id")
      .unwrap();
    statement
      .query_map((), |row| row.get(0))
      .unwrap()
      .collect::<Result<_, _>>()
      .unwrap()
  }

  /// Tag names of one record, by name.
  fn names_of(connection: &Connection, owner: TagOwner) -> Vec<String> {
    let (table, id) = owner.table();
    let mut names: Vec<String> = read(connection)
      .unwrap()
      .into_iter()
      .filter_map(|mut tag| tag.links_of(table).contains(&id).then_some(tag.name))
      .collect();
    names.sort();
    names
  }

  #[test]
  fn clean_names_trims_and_drops_repeats() {
    let names: Vec<String> = [" Brakes ", "", "  ", "brakes", "Rust proof", "BRAKES"]
      .iter()
      .map(|name| name.to_string())
      .collect();
    assert_eq!(clean_names(&names), vec!["Brakes", "Rust proof"]);
  }

  #[test]
  fn reuses_tags_without_regard_to_case_and_end_spaces() {
    let connection = database();
    set(&connection, TagOwner::Item(2), &["brakes", "  ENGINE "]).unwrap();
    assert_eq!(
      names_of(&connection, TagOwner::Item(2)),
      vec!["Brakes", "Engine"]
    );
    // No new tag; blank tag 3 stays, item 1 has it.
    assert_eq!(tag_names(&connection), vec!["Brakes", "Engine", "  "]);
  }

  #[test]
  fn makes_new_tags_on_save() {
    let connection = database();
    set(
      &connection,
      TagOwner::Labour(1),
      &[" Oil  change ", "oil  CHANGE", "Brakes"],
    )
    .unwrap();
    assert_eq!(
      names_of(&connection, TagOwner::Labour(1)),
      vec!["Brakes", "Oil  change"]
    );
    assert_eq!(
      tag_names(&connection),
      vec!["Brakes", "Engine", "  ", "Oil  change"]
    );
  }

  #[test]
  fn replaces_links_of_owner_only() {
    let connection = database();
    set(&connection, TagOwner::Assembly(1), &["Engine"]).unwrap();
    set(&connection, TagOwner::Item(1), &["Engine", "Kit"]).unwrap();
    assert_eq!(
      names_of(&connection, TagOwner::Item(1)),
      vec!["Engine", "Kit"]
    );
    assert_eq!(names_of(&connection, TagOwner::ItemBox(1)), vec!["Brakes"]);
    assert_eq!(names_of(&connection, TagOwner::Assembly(1)), vec!["Engine"]);
    assert!(names_of(&connection, TagOwner::Item(2)).is_empty());
  }

  #[test]
  fn deletes_tags_that_no_record_has() {
    let connection = database();
    // Item 1 drops Brakes, Engine and blank tag: Brakes stays (box 1).
    set(&connection, TagOwner::Item(1), &[]).unwrap();
    assert_eq!(tag_names(&connection), vec!["Brakes"]);
    set(&connection, TagOwner::ItemBox(1), &["Engine"]).unwrap();
    assert_eq!(tag_names(&connection), vec!["Engine"]);
    assert_eq!(names_of(&connection, TagOwner::ItemBox(1)), vec!["Engine"]);
  }

  /// Tag 4 has only a link with a NULL item, tag 5 only a link to a deleted
  /// labour, Engine also a link to that labour: these links do not count.
  #[test]
  fn links_without_owner_record_do_not_count() {
    let connection = database();
    connection
      .pragma_update(None, "foreign_keys", false)
      .unwrap();
    connection
      .execute_batch(
        "INSERT INTO tag (id, name) VALUES (4, 'Stale'), (5, 'Gone');
         INSERT INTO junc_item_tag (tag_id, item_id) VALUES (4, NULL);
         INSERT INTO junc_labour_tag (tag_id, labour_id) VALUES (5, 9), (2, 9);",
      )
      .unwrap();
    connection
      .pragma_update(None, "foreign_keys", true)
      .unwrap();

    let tags = read(&connection).unwrap();
    let engine = tags.iter().find(|tag| tag.name == "Engine").unwrap();
    assert_eq!(engine.items, vec![1]);
    assert!(engine.labour.is_empty());
    let gone = tags.iter().find(|tag| tag.name == "Gone").unwrap();
    assert!(gone.labour.is_empty());

    set(&connection, TagOwner::Item(2), &["Brakes"]).unwrap();
    assert_eq!(tag_names(&connection), vec!["Brakes", "Engine", "  "]);
    let stale_links: i64 = connection
      .query_row(
        "SELECT (SELECT COUNT(*) FROM junc_item_tag WHERE tag_id IN (4, 5))
              + (SELECT COUNT(*) FROM junc_labour_tag WHERE tag_id IN (4, 5))",
        (),
        |row| row.get(0),
      )
      .unwrap();
    assert_eq!(stale_links, 0);
  }

  #[test]
  fn refuses_unknown_owner_and_changes_nothing() {
    let connection = database();
    assert!(set(&connection, TagOwner::Labour(9), &["New"]).is_err());
    assert!(set(&connection, TagOwner::ItemBox(9), &[]).is_err());
    assert_eq!(tag_names(&connection), vec!["Brakes", "Engine", "  "]);
  }

  #[test]
  fn refuses_archived_owner_and_changes_nothing() {
    use crate::backend::db::tables::archive::ARCHIVED_RECORD;
    let connection = database();
    connection
      .execute("UPDATE item SET archived = 1 WHERE id = 1", ())
      .unwrap();
    assert_eq!(
      set(&connection, TagOwner::Item(1), &["New"]).unwrap_err(),
      ARCHIVED_RECORD
    );
    assert_eq!(
      names_of(&connection, TagOwner::Item(1)),
      vec!["Brakes", "Engine"]
    );
    assert_eq!(tag_names(&connection), vec!["Brakes", "Engine", "  "]);
  }

  #[test]
  fn reads_tags_with_links_by_name() {
    let connection = database();
    connection
      .execute_batch(
        "INSERT INTO tag (id, name) VALUES (4, ' alignment '), (5, NULL);
         INSERT INTO junc_labour_tag (tag_id, labour_id) VALUES (4, 1);
         INSERT INTO junc_assembly_tag (tag_id, assembly_id) VALUES (4, 1), (NULL, 1);
         INSERT INTO junc_item_tag (tag_id, item_id) VALUES (2, 2);",
      )
      .unwrap();
    let tag = |id: i64,
               name: &str,
               items: Vec<i64>,
               item_boxes: Vec<i64>,
               labour: Vec<i64>,
               assemblies: Vec<i64>| TagWithLinks {
      id,
      name: name.into(),
      items,
      item_boxes,
      labour,
      assemblies,
    };
    assert_eq!(
      read(&connection).unwrap(),
      vec![
        tag(4, "alignment", vec![], vec![], vec![1], vec![1]),
        tag(1, "Brakes", vec![1], vec![1], vec![], vec![]),
        tag(2, "Engine", vec![1, 2], vec![], vec![], vec![]),
      ]
    );
  }

  /// SS-210 type change moves tag links to new record.
  #[test]
  fn type_change_moves_tags() {
    let connection = database();
    set(&connection, TagOwner::Item(2), &["Clips"]).unwrap();
    let record = NewInventoryRecord::ItemBox(ItemBox {
      sku: Some("I2".into()),
      name: "Clip".into(),
      contained_item_id: Some(1),
      contained_quantity: Some(10),
      ..Default::default()
    });
    let transaction = connection.unchecked_transaction().unwrap();
    change_type(&transaction, InventoryType::Item, 2, record).unwrap();
    transaction.commit().unwrap();

    let new_id: i64 = connection
      .query_row("SELECT MAX(id) FROM item_box", (), |row| row.get(0))
      .unwrap();
    assert_eq!(
      names_of(&connection, TagOwner::ItemBox(new_id)),
      vec!["Clips"]
    );
    assert!(names_of(&connection, TagOwner::Item(2)).is_empty());
    assert_eq!(
      tag_names(&connection),
      vec!["Brakes", "Engine", "  ", "Clips"]
    );
  }

  #[test]
  fn owner_json_shape() {
    let owner: TagOwner = serde_json::from_str(r#"{"itemBox": 4}"#).unwrap();
    assert!(matches!(owner, TagOwner::ItemBox(4)));
    let owner: TagOwner = serde_json::from_str(r#"{"labour": 2}"#).unwrap();
    assert!(matches!(owner, TagOwner::Labour(2)));
    let owner: TagOwner = serde_json::from_str(r#"{"assembly": 1}"#).unwrap();
    assert!(matches!(owner, TagOwner::Assembly(1)));
  }
}
