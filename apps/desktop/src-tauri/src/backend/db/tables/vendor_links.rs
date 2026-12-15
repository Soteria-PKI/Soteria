//! Vendor links of items and boxes (SS-259): a vendor, a cost and an optional
//! vendor SKU. An item or a box with links has exactly 1 preferred link.
//! Frontend reads links with generic commands (`read_junc_item_vendor`,
//! `read_junc_item_box_vendor`); only `set_vendor_links` writes them.

use super::archive::refuse_archived;
use super::complete_service::{in_transaction, sql};
use rusqlite::Connection;
use serde::Deserialize;
use std::collections::HashSet;
use ts_rs::TS;

/// Item or box that owns links, with its id: `{ item: 3 }` or
/// `{ itemBox: 3 }`.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VendorLinkOwner {
  Item(i64),
  ItemBox(i64),
}

impl VendorLinkOwner {
  /// Owner table, link table and owner id.
  fn tables(self) -> (&'static str, &'static str, i64) {
    match self {
      VendorLinkOwner::Item(id) => ("item", "junc_item_vendor", id),
      VendorLinkOwner::ItemBox(id) => ("item_box", "junc_item_box_vendor", id),
    }
  }
}

/// One vendor link to write. `cost` is cost of one unit (or one box) from
/// this vendor; empty only keeps a link that migration made without a cost
/// (frontend asks a cost for a new link). An empty or blank `vendor_sku` is
/// stored as empty.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VendorLinkInput {
  vendor_id: i64,
  cost: Option<f64>,
  vendor_sku: Option<String>,
  preferred: bool,
}

/// Replaces all vendor links of `owner` with `links`, in one transaction.
/// Refused: a vendor 2 times, a cost below 0, a list with links but not
/// exactly 1 preferred link, an unknown owner or vendor. An empty list
/// removes all links.
#[tauri::command]
pub(crate) fn set_vendor_links(
  owner: VendorLinkOwner,
  links: Vec<VendorLinkInput>,
) -> Result<(), String> {
  validate(&links)?;
  in_transaction(|connection| replace(connection, owner, &links))
}

fn validate(links: &[VendorLinkInput]) -> Result<(), String> {
  let mut seen = HashSet::new();
  for link in links {
    if !seen.insert(link.vendor_id) {
      return Err(format!(
        "Vendor {} is in the list more than once",
        link.vendor_id
      ));
    }
    if link.cost.is_some_and(|cost| cost.is_nan() || cost < 0.0) {
      return Err(format!(
        "The cost of vendor {} must be 0 or more",
        link.vendor_id
      ));
    }
  }
  let preferred = links.iter().filter(|link| link.preferred).count();
  if !links.is_empty() && preferred != 1 {
    return Err(format!(
      "Exactly 1 vendor must be preferred, not {preferred}"
    ));
  }
  Ok(())
}

fn replace(
  connection: &Connection,
  owner: VendorLinkOwner,
  links: &[VendorLinkInput],
) -> Result<(), String> {
  let (table, link_table, id) = owner.tables();
  let exists: bool = sql(connection.query_row(
    &format!("SELECT COUNT(*) > 0 FROM {table} WHERE id = ?1"),
    (id,),
    |row| row.get(0),
  ))?;
  if !exists {
    return Err(format!("{table} {id} not found"));
  }
  refuse_archived(connection, table, id)?;

  sql(connection.execute(
    &format!("DELETE FROM {link_table} WHERE {table}_id = ?1"),
    (id,),
  ))?;
  let mut statement = sql(connection.prepare(&format!(
    "INSERT INTO {link_table} ({table}_id, vendor_id, cost, vendor_sku, preferred)
     VALUES (?1, ?2, ?3, ?4, ?5)"
  )))?;
  for link in links {
    let vendor_sku = link
      .vendor_sku
      .as_deref()
      .map(str::trim)
      .filter(|sku| !sku.is_empty());
    statement
      .execute((id, link.vendor_id, link.cost, vendor_sku, link.preferred))
      .map_err(|error| format!("Vendor {}: {error}", link.vendor_id))?;
  }
  Ok(())
}

/// Adds a link of `owner` to vendor `vendor_id` with `cost`, in transaction
/// of caller (SS-265). It is preferred when `owner` has no links yet. Same
/// refusals as `set_vendor_links`, and a vendor that `owner` has a link to.
pub(crate) fn add_link(
  connection: &Connection,
  owner: VendorLinkOwner,
  vendor_id: i64,
  cost: Option<f64>,
) -> Result<(), String> {
  let (table, link_table, id) = owner.tables();
  let mut statement = sql(connection.prepare(&format!(
    "SELECT vendor_id, cost, vendor_sku, preferred FROM {link_table}
     WHERE {table}_id = ?1"
  )))?;
  let rows = sql(statement.query_map((id,), |row| {
    Ok(VendorLinkInput {
      vendor_id: row.get(0)?,
      cost: row.get(1)?,
      vendor_sku: row.get(2)?,
      preferred: row.get(3)?,
    })
  }))?;
  let mut links = sql(rows.collect::<rusqlite::Result<Vec<_>>>())?;
  links.push(VendorLinkInput {
    vendor_id,
    cost,
    vendor_sku: None,
    preferred: links.is_empty(),
  });
  validate(&links)?;
  replace(connection, owner, &links)
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Vendors 1 to 3, item 1 with a preferred link to vendor 1, box 1 without
  /// links. Foreign keys on, as `open`.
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
        "INSERT INTO vendor (id, name) VALUES (1, 'A'), (2, 'B'), (3, 'C');
         INSERT INTO item (id, name, cost) VALUES (1, 'Pad', 4.0);
         INSERT INTO item_box (id, name) VALUES (1, 'Pad box');
         INSERT INTO junc_item_vendor (item_id, vendor_id, cost, preferred) VALUES (1, 1, 4.0, 1);",
      )
      .unwrap();
    connection
  }

  /// Runs `set_vendor_links` work on `connection`: kept only on success.
  fn set(
    connection: &Connection,
    owner: VendorLinkOwner,
    links: &[VendorLinkInput],
  ) -> Result<(), String> {
    validate(links)?;
    let transaction = connection.unchecked_transaction().unwrap();
    let result = replace(&transaction, owner, links);
    if result.is_ok() {
      transaction.commit().unwrap();
    }
    result
  }

  fn link(vendor_id: i64, cost: f64, preferred: bool) -> VendorLinkInput {
    VendorLinkInput {
      vendor_id,
      cost: Some(cost),
      vendor_sku: None,
      preferred,
    }
  }

  type Row = (i64, Option<f64>, Option<String>, bool);

  fn links(connection: &Connection, table: &str, owner: &str) -> Vec<Row> {
    let mut statement = connection
      .prepare(&format!(
        "SELECT vendor_id, cost, vendor_sku, preferred FROM {table}
         WHERE {owner}_id = 1 ORDER BY vendor_id"
      ))
      .unwrap();
    statement
      .query_map((), |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
      })
      .unwrap()
      .collect::<Result<_, _>>()
      .unwrap()
  }

  #[test]
  fn refuses_archived_owner() {
    use crate::backend::db::tables::archive::ARCHIVED_RECORD;
    let connection = database();
    connection
      .execute_batch("UPDATE item SET archived = 1; UPDATE item_box SET archived = 1;")
      .unwrap();
    assert_eq!(
      set(&connection, VendorLinkOwner::Item(1), &[]).unwrap_err(),
      ARCHIVED_RECORD
    );
    assert_eq!(
      set(
        &connection,
        VendorLinkOwner::ItemBox(1),
        &[link(2, 1.0, true)]
      )
      .unwrap_err(),
      ARCHIVED_RECORD
    );
    assert_eq!(
      links(&connection, "junc_item_vendor", "item"),
      vec![(1, Some(4.0), None, true)]
    );
  }

  #[test]
  fn replaces_all_links() {
    let connection = database();
    let mut second = link(3, 2.5, false);
    second.vendor_sku = Some("  C-77 ".into());
    let mut blank = link(1, 0.0, false);
    blank.vendor_sku = Some("  ".into());
    set(
      &connection,
      VendorLinkOwner::Item(1),
      &[link(2, 3.75, true), second, blank],
    )
    .unwrap();

    assert_eq!(
      links(&connection, "junc_item_vendor", "item"),
      vec![
        (1, Some(0.0), None, false),
        (2, Some(3.75), None, true),
        (3, Some(2.5), Some("C-77".into()), false),
      ]
    );
  }

  #[test]
  fn keeps_empty_cost() {
    let connection = database();
    let mut old = link(1, 0.0, false);
    old.cost = None;
    set(
      &connection,
      VendorLinkOwner::Item(1),
      &[old, link(2, 1.0, true)],
    )
    .unwrap();
    assert_eq!(
      links(&connection, "junc_item_vendor", "item")[0],
      (1, None, None, false)
    );
  }

  #[test]
  fn writes_box_links() {
    let connection = database();
    set(
      &connection,
      VendorLinkOwner::ItemBox(1),
      &[link(2, 10.0, true)],
    )
    .unwrap();
    assert_eq!(
      links(&connection, "junc_item_box_vendor", "item_box"),
      vec![(2, Some(10.0), None, true)]
    );
    // Item links do not change.
    assert_eq!(links(&connection, "junc_item_vendor", "item").len(), 1);
  }

  #[test]
  fn empty_list_removes_links() {
    let connection = database();
    set(&connection, VendorLinkOwner::Item(1), &[]).unwrap();
    assert!(links(&connection, "junc_item_vendor", "item").is_empty());
  }

  #[test]
  fn refuses_bad_lists_and_changes_nothing() {
    let connection = database();
    let before = links(&connection, "junc_item_vendor", "item");
    let item = VendorLinkOwner::Item(1);

    // Vendor 2 times.
    assert!(
      set(
        &connection,
        item,
        &[link(2, 1.0, true), link(2, 1.0, false)]
      )
      .is_err()
    );
    // 0 and 2 preferred links.
    assert!(set(&connection, item, &[link(2, 1.0, false)]).is_err());
    assert!(set(&connection, item, &[link(2, 1.0, true), link(3, 1.0, true)]).is_err());
    // Negative cost.
    assert!(set(&connection, item, &[link(2, -0.01, true)]).is_err());
    // Unknown vendor: rolled back after delete of old links.
    assert!(set(&connection, item, &[link(9, 1.0, true)]).is_err());
    // Unknown owner.
    assert!(set(&connection, VendorLinkOwner::Item(9), &[link(2, 1.0, true)]).is_err());

    assert_eq!(links(&connection, "junc_item_vendor", "item"), before);
  }

  #[test]
  fn added_link_is_preferred_only_when_first() {
    let connection = database();
    add_link(&connection, VendorLinkOwner::Item(1), 2, Some(3.0)).unwrap();
    assert_eq!(
      links(&connection, "junc_item_vendor", "item"),
      vec![(1, Some(4.0), None, true), (2, Some(3.0), None, false)]
    );
    add_link(&connection, VendorLinkOwner::ItemBox(1), 3, None).unwrap();
    assert_eq!(
      links(&connection, "junc_item_box_vendor", "item_box"),
      vec![(3, None, None, true)]
    );
    // Vendor 2 times, and a negative cost.
    assert!(add_link(&connection, VendorLinkOwner::Item(1), 2, Some(1.0)).is_err());
    assert!(add_link(&connection, VendorLinkOwner::Item(1), 3, Some(-1.0)).is_err());
  }

  #[test]
  fn owner_json_shape() {
    let item: VendorLinkOwner = serde_json::from_str(r#"{"item": 3}"#).unwrap();
    assert!(matches!(item, VendorLinkOwner::Item(3)));
    let item_box: VendorLinkOwner = serde_json::from_str(r#"{"itemBox": 4}"#).unwrap();
    assert!(matches!(item_box, VendorLinkOwner::ItemBox(4)));
  }
}
