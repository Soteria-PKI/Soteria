//! Services with their labour, item, and assembly lines. A working copy
//! (`version_of` empty) is what manager edits. Publish freezes it as next
//! version (see `service_migration::freeze_version`); web side and
//! appointments only use versions.

use super::complete_assembly::price_sql;
use super::crud_tables::{Assembly, Item, Labour, Service};
use crate::backend::db::service_migration::{
  LINE_KINDS, STATUS_PUBLISHED, STATUS_VERSION, freeze_version,
};
use crate::backend::web_portal::{mark_unsent, push_after_change};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// Status ids from `service_status`, next to those in `service_migration`.
pub(crate) const STATUS_DRAFT: i64 = 1;
pub(crate) const STATUS_ARCHIVED: i64 = 3;

/// Two prices closer than this are equal (prices have 2 decimals).
pub(crate) const PRICE_EPSILON: f64 = 0.005;

/// One labour on a service and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceLabourLine {
  labour: Labour,
  quantity: i64,
}

/// One item on a service and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceItemLine {
  item: Item,
  quantity: i64,
}

/// One assembly on a service and its quantity.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceAssemblyLine {
  assembly: Assembly,
  quantity: i64,
  /// Manual price of the assembly, else its calculated price. Line price is
  /// this × quantity.
  effective_price: f64,
}

/// A working copy with its lines and values that Rust calculates.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteService {
  service: Service,
  labours: Vec<ServiceLabourLine>,
  items: Vec<ServiceItemLine>,
  assemblies: Vec<ServiceAssemblyLine>,
  /// Sum of current price × quantity of all lines.
  calculated_price: f64,
  /// Sum of labour duration × quantity, in minutes.
  duration: i64,
  /// Final price of newest version, if service was ever published.
  current_price: Option<f64>,
  /// Number of newest version, if any.
  current_version: Option<i64>,
  /// Publish date (YYYY-MM-DD) of newest version, if any.
  current_published_on: Option<String>,
  /// Published, and working copy differs from newest version.
  has_unpublished_changes: bool,
}

/// A line to write. `id` is id of labour, item, or assembly, depending on list.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceLineInput {
  id: i64,
  quantity: i64,
}

/// A working copy and its full list of lines, sent to create or update. Lines
/// replace all existing lines. Status and version fields are ignored.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CompleteServiceInput {
  service: Service,
  labours: Vec<ServiceLineInput>,
  items: Vec<ServiceLineInput>,
  assemblies: Vec<ServiceLineInput>,
}

/// One frozen version of a service, for version history.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceVersion {
  /// Row id of version (appointments point to it).
  id: i64,
  version_number: i64,
  /// Publish date (YYYY-MM-DD).
  published_on: Option<String>,
  /// Final price of version.
  price: Option<f64>,
  /// Newest version of service.
  is_newest: bool,
}

/// Reads all working copies (drafts, published, archived) with their lines.
#[tauri::command]
pub(crate) fn read_complete_service() -> Result<Vec<CompleteService>, String> {
  let connection = open()?;
  let ids: Vec<i64> = sql(
    connection
      .prepare("SELECT id FROM service WHERE version_of IS NULL ORDER BY name")
      .and_then(|mut statement| {
        statement
          .query_map([], |row| row.get(0))?
          .collect::<rusqlite::Result<_>>()
      }),
  )?;
  ids
    .into_iter()
    .map(|id| read(&connection, id)?.ok_or_else(|| format!("Service {id} not found")))
    .collect()
}

/// Reads one working copy. Returns `None` for an unknown id or a version.
#[tauri::command]
pub(crate) fn read_one_complete_service(id: i64) -> Result<Option<CompleteService>, String> {
  read(&open()?, id)
}

/// Creates a draft and its lines. Returns id of new service.
#[tauri::command]
pub(crate) fn create_complete_service(service: CompleteServiceInput) -> Result<i64, String> {
  in_transaction(|connection| create(connection, service))
}

/// Saves a working copy and replaces its lines. Status does not change.
#[tauri::command]
pub(crate) fn update_complete_service(service: CompleteServiceInput) -> Result<(), String> {
  in_transaction(|connection| update(connection, service))
}

/// Publishes a draft or a published service. Returns id of new version, or
/// `None` when nothing changed since newest version. Then sends it to web
/// portal (Q55: a failed send does not fail publish).
#[tauri::command]
pub(crate) fn publish_service(id: i64) -> Result<Option<i64>, String> {
  with_web_push(id, |connection| publish(connection, id))
}

/// Archives a working copy. Its versions stay for old appointments. Web
/// portal hides it.
#[tauri::command]
pub(crate) fn archive_service(id: i64) -> Result<(), String> {
  with_web_push(id, |connection| {
    set_status(
      connection,
      id,
      &[STATUS_DRAFT, STATUS_PUBLISHED],
      STATUS_ARCHIVED,
    )
  })
}

/// Sets an archived service back to draft. It stays hidden on web portal.
#[tauri::command]
pub(crate) fn restore_service(id: i64) -> Result<(), String> {
  with_web_push(id, |connection| {
    set_status(connection, id, &[STATUS_ARCHIVED], STATUS_DRAFT)
  })
}

/// Deletes a draft that was never published (no version), with its lines.
#[tauri::command]
pub(crate) fn delete_draft_service(id: i64) -> Result<(), String> {
  in_transaction(|connection| delete_draft(connection, id))
}

/// Saves internal notes of a working copy in any status, apart from rest of
/// service. Notes never go to web side, so they are not a change to publish.
#[tauri::command]
pub(crate) fn update_service_notes(id: i64, notes: Option<String>) -> Result<(), String> {
  in_transaction(|connection| update_notes(connection, id, notes))
}

/// Lists versions of a working copy, newest first. Empty for a service that
/// was never published.
#[tauri::command]
pub(crate) fn read_service_versions(id: i64) -> Result<Vec<ServiceVersion>, String> {
  versions(&open()?, id)
}

/// Copies a version of a working copy back into that working copy: name,
/// description, category, employee, manual price, and lines. Status and
/// internal notes do not change. Refused on an archived service.
#[tauri::command]
pub(crate) fn restore_service_version(id: i64, version_number: i64) -> Result<(), String> {
  with_web_push(id, |connection| {
    restore_version(connection, id, version_number)
  })
}

/// Runs `change` of working copy `id` in a transaction that also marks it
/// unsent to web portal (see `web_portal::service_push`), then starts its
/// send in background and returns at once.
fn with_web_push<T>(
  id: i64,
  change: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
  let value = in_transaction(|connection| {
    let value = change(connection)?;
    mark_unsent(connection, id)?;
    Ok(value)
  })?;
  tauri::async_runtime::spawn(push_after_change(id));
  Ok(value)
}

fn versions(connection: &Connection, id: i64) -> Result<Vec<ServiceVersion>, String> {
  working_copy(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  let mut versions: Vec<ServiceVersion> = sql(
    connection
      .prepare(&format!(
        "SELECT id, version_number, published_on, price FROM service
         WHERE version_of = ?1 AND status_id = {STATUS_VERSION}
         ORDER BY version_number DESC"
      ))
      .and_then(|mut statement| {
        statement
          .query_map((id,), |row| {
            Ok(ServiceVersion {
              id: row.get(0)?,
              version_number: row.get(1)?,
              published_on: row.get(2)?,
              price: row.get(3)?,
              is_newest: false,
            })
          })?
          .collect()
      }),
  )?;
  if let Some(newest) = versions.first_mut() {
    newest.is_newest = true;
  }
  Ok(versions)
}

fn restore_version(connection: &Connection, id: i64, version_number: i64) -> Result<(), String> {
  let working = working_copy(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  if working.status_id == STATUS_ARCHIVED {
    return Err("Restore the service before you restore a version of it".into());
  }
  let version = sql(
    connection
      .query_row(
        &format!(
          "SELECT * FROM service
           WHERE version_of = ?1 AND version_number = ?2 AND status_id = {STATUS_VERSION}"
        ),
        (id, version_number),
        Service::from_row,
      )
      .optional(),
  )?
  .ok_or_else(|| format!("Service {id} has no version {version_number}"))?;

  // A version keeps only its final price, so it always comes back as manual
  // price (no guess from line total).
  sql(connection.execute(
    "UPDATE service SET name = ?1, description = ?2, category_id = ?3, employee_id = ?4,
       price = ?5 WHERE id = ?6",
    (
      &version.name,
      &version.description,
      version.category_id,
      version.employee_id,
      version.price,
      id,
    ),
  ))?;
  for kind in LINE_KINDS {
    sql(connection.execute(
      &format!("DELETE FROM junc_service_{kind} WHERE service_id = ?1"),
      (id,),
    ))?;
    sql(connection.execute(
      &format!(
        "INSERT INTO junc_service_{kind} (service_id, {kind}_id, quantity)
           SELECT ?1, {kind}_id, quantity FROM junc_service_{kind} WHERE service_id = ?2"
      ),
      (id, version.id),
    ))?;
  }
  Ok(())
}

fn update_notes(connection: &Connection, id: i64, notes: Option<String>) -> Result<(), String> {
  working_copy(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  let notes = notes
    .map(|text| text.trim().to_string())
    .filter(|text| !text.is_empty());
  sql(connection.execute(
    "UPDATE service SET notes_internal = ?1 WHERE id = ?2",
    (notes, id),
  ))?;
  Ok(())
}

/// One line as `(kind, target id, quantity, price)`. Price is current price of
/// target for a working copy, or frozen unit price for a version.
type LineKey = (&'static str, i64, i64, f64);

fn read(connection: &Connection, id: i64) -> Result<Option<CompleteService>, String> {
  let service = match working_copy(connection, id)? {
    Some(service) => service,
    None => return Ok(None),
  };

  let labours = lines(connection, id, "labour", |row| {
    Ok(ServiceLabourLine {
      labour: Labour::from_row(row)?,
      quantity: row.get("line_quantity")?,
    })
  })?;
  let items = lines(connection, id, "item", |row| {
    Ok(ServiceItemLine {
      item: Item::from_row(row)?,
      quantity: row.get("line_quantity")?,
    })
  })?;
  let assemblies = lines(connection, id, "assembly", |row| {
    Ok(ServiceAssemblyLine {
      assembly: Assembly::from_row(row)?,
      quantity: row.get("line_quantity")?,
      effective_price: row.get::<_, Option<f64>>("line_price")?.unwrap_or(0.0),
    })
  })?;

  let current = line_keys(connection, id, false)?;
  let calculated_price: f64 = current
    .iter()
    .map(|(_, _, quantity, price)| price * *quantity as f64)
    .sum();
  let duration: i64 = sql(connection.query_row(
    &format!("SELECT {}", labour_minutes_sql("?1")),
    (id,),
    |row| row.get(0),
  ))?;

  let newest = newest_version(connection, id)?;
  let has_unpublished_changes = service.status_id == STATUS_PUBLISHED
    && match &newest {
      Some(version) => differs(
        &service,
        calculated_price,
        &current,
        version,
        &line_keys(connection, version.id, true)?,
      ),
      None => true,
    };

  Ok(Some(CompleteService {
    current_price: newest.as_ref().and_then(|version| version.price),
    current_version: newest.as_ref().and_then(|version| version.version_number),
    current_published_on: newest.and_then(|version| version.published_on),
    service,
    labours,
    items,
    assemblies,
    calculated_price,
    duration,
    has_unpublished_changes,
  }))
}

fn create(connection: &Connection, input: CompleteServiceInput) -> Result<i64, String> {
  validate(&input)?;
  let mut service = input.service;
  service.status_id = STATUS_DRAFT;
  service.version_of = None;
  service.version_number = None;
  service.published_on = None;
  let id = sql(service.insert(connection))?;
  write_lines(
    connection,
    id,
    &input.labours,
    &input.items,
    &input.assemblies,
  )?;
  Ok(id)
}

fn update(connection: &Connection, input: CompleteServiceInput) -> Result<(), String> {
  validate(&input)?;
  let id = input.service.id;
  let stored = working_copy(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  let mut service = input.service;
  service.status_id = stored.status_id;
  service.version_of = None;
  service.version_number = None;
  service.published_on = None;
  sql(service.update(connection))?;
  for kind in LINE_KINDS {
    sql(connection.execute(
      &format!("DELETE FROM junc_service_{kind} WHERE service_id = ?1"),
      (id,),
    ))?;
  }
  write_lines(
    connection,
    id,
    &input.labours,
    &input.items,
    &input.assemblies,
  )
}

fn publish(connection: &Connection, id: i64) -> Result<Option<i64>, String> {
  let complete = read(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  let service = &complete.service;
  if service.status_id == STATUS_ARCHIVED {
    return Err("Restore the service before you publish it".into());
  }
  if service.name.trim().is_empty() {
    return Err("The service needs a name before you publish it".into());
  }
  if complete.labours.is_empty() {
    return Err("The service needs at least 1 labour line before you publish it".into());
  }
  let has_archived_line = complete.labours.iter().any(|line| line.labour.archived)
    || complete.items.iter().any(|line| line.item.archived)
    || complete
      .assemblies
      .iter()
      .any(|line| line.assembly.archived);
  if has_archived_line {
    return Err(ARCHIVED_LINES.into());
  }

  let unchanged = match newest_version(connection, id)? {
    Some(version) => !differs(
      service,
      complete.calculated_price,
      &line_keys(connection, id, false)?,
      &version,
      &line_keys(connection, version.id, true)?,
    ),
    None => false,
  };
  sql(connection.execute(
    "UPDATE service SET status_id = ?1 WHERE id = ?2",
    (STATUS_PUBLISHED, id),
  ))?;
  if unchanged {
    return Ok(None);
  }
  Ok(Some(sql(freeze_version(connection, id))?))
}

/// Error of a publish of a working copy with a line of an archived item,
/// labour or assembly (SS-264).
pub(crate) const ARCHIVED_LINES: &str = "Replace the archived lines before you publish.";

fn delete_draft(connection: &Connection, id: i64) -> Result<(), String> {
  let service = working_copy(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  if service.status_id != STATUS_DRAFT || newest_version(connection, id)?.is_some() {
    return Err("Only a draft that was never published can be deleted".into());
  }
  // Lines go with it (ON DELETE CASCADE; foreign keys are on).
  sql(connection.execute("DELETE FROM service WHERE id = ?1", (id,)))?;
  Ok(())
}

fn set_status(connection: &Connection, id: i64, from: &[i64], to: i64) -> Result<(), String> {
  let service = working_copy(connection, id)?.ok_or_else(|| not_working_copy(id))?;
  if !from.contains(&service.status_id) {
    return Err(format!(
      "Service {id} cannot change from status {} to {to}",
      service.status_id
    ));
  }
  sql(connection.execute("UPDATE service SET status_id = ?1 WHERE id = ?2", (to, id)))?;
  Ok(())
}

/// Rejects an empty name, a manual price below 0, a quantity below 1, and an
/// id that occurs twice in one list.
fn validate(input: &CompleteServiceInput) -> Result<(), String> {
  if input.service.name.trim().is_empty() {
    return Err("The service needs a name".into());
  }
  if input.service.price.is_some_and(|price| price < 0.0) {
    return Err("The manual price must be 0 or more".into());
  }
  for (kind, lines) in [
    ("labour", &input.labours),
    ("item", &input.items),
    ("assembly", &input.assemblies),
  ] {
    let mut seen = HashSet::new();
    for line in lines {
      if line.quantity < 1 {
        return Err(format!(
          "The quantity of {kind} {} must be 1 or more",
          line.id
        ));
      }
      if !seen.insert(line.id) {
        return Err(format!(
          "The {kind} {} is on the service more than once",
          line.id
        ));
      }
    }
  }
  Ok(())
}

fn write_lines(
  connection: &Connection,
  id: i64,
  labours: &[ServiceLineInput],
  items: &[ServiceLineInput],
  assemblies: &[ServiceLineInput],
) -> Result<(), String> {
  for (kind, lines) in [
    ("labour", labours),
    ("item", items),
    ("assembly", assemblies),
  ] {
    for line in lines {
      sql(connection.execute(
        &format!(
          "INSERT INTO junc_service_{kind} (service_id, {kind}_id, quantity) VALUES (?1, ?2, ?3)"
        ),
        (id, line.id, line.quantity),
      ))?;
    }
  }
  Ok(())
}

/// Working copy with this id, or `None` for an unknown id or a version.
fn working_copy(connection: &Connection, id: i64) -> Result<Option<Service>, String> {
  sql(
    connection
      .query_row(
        "SELECT * FROM service WHERE id = ?1 AND version_of IS NULL",
        (id,),
        Service::from_row,
      )
      .optional(),
  )
}

fn newest_version(connection: &Connection, id: i64) -> Result<Option<Service>, String> {
  sql(
    connection
      .query_row(
        &format!(
          "SELECT * FROM service WHERE version_of = ?1 AND status_id = {STATUS_VERSION}
           ORDER BY version_number DESC LIMIT 1"
        ),
        (id,),
        Service::from_row,
      )
      .optional(),
  )
}

/// Newest version of a published service (SS-266): `id` is its working copy
/// or one of its versions. `None` when that working copy is not published
/// (draft or archived) or has no version.
pub(crate) fn newest_published_version(
  connection: &Connection,
  id: i64,
) -> rusqlite::Result<Option<i64>> {
  connection
    .query_row(
      &format!(
        "SELECT version.id FROM service AS working
         JOIN service AS version
           ON version.version_of = working.id AND version.status_id = {STATUS_VERSION}
         WHERE working.id = COALESCE((SELECT version_of FROM service WHERE id = ?1), ?1)
           AND working.status_id = {STATUS_PUBLISHED}
         ORDER BY version.version_number DESC LIMIT 1"
      ),
      (id,),
      |row| row.get(0),
    )
    .optional()
}

/// Lines of one kind, joined with their target and sorted by target name.
fn lines<T>(
  connection: &Connection,
  id: i64,
  kind: &str,
  map: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, String> {
  // `line_quantity` is aliased: items also have a `quantity` column (stock).
  let price = price_sql(kind, "target");
  sql(
    connection
      .prepare(&format!(
        "SELECT target.*, line.quantity AS line_quantity, {price} AS line_price
         FROM junc_service_{kind} AS line JOIN {kind} AS target ON target.id = line.{kind}_id
         WHERE line.service_id = ?1 ORDER BY target.name"
      ))
      .and_then(|mut statement| statement.query_map((id,), map)?.collect()),
  )
}

/// All lines of a service, sorted, with current prices (`frozen` false) or
/// frozen unit prices (`frozen` true).
fn line_keys(connection: &Connection, id: i64, frozen: bool) -> Result<Vec<LineKey>, String> {
  let mut keys = Vec::new();
  for kind in LINE_KINDS {
    let price = if frozen {
      "line.unit_price".to_string()
    } else {
      price_sql(kind, "target")
    };
    let rows: Vec<(i64, i64, Option<f64>)> = sql(
      connection
        .prepare(&format!(
          "SELECT line.{kind}_id, line.quantity, {price}
           FROM junc_service_{kind} AS line JOIN {kind} AS target ON target.id = line.{kind}_id
           WHERE line.service_id = ?1 ORDER BY line.{kind}_id"
        ))
        .and_then(|mut statement| {
          statement
            .query_map((id,), |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect()
        }),
    )?;
    keys.extend(
      rows
        .into_iter()
        .map(|(target, quantity, price)| (kind, target, quantity, price.unwrap_or(0.0))),
    );
  }
  Ok(keys)
}

/// Whether working copy differs from a version in a way that web side sees:
/// name, category, a line, a quantity, a current price, or final price.
/// Description, internal notes, and employee do not count.
fn differs(
  working: &Service,
  calculated_price: f64,
  working_lines: &[LineKey],
  version: &Service,
  version_lines: &[LineKey],
) -> bool {
  let same_price = |a: f64, b: f64| (a - b).abs() < PRICE_EPSILON;
  let final_price = working.price.unwrap_or(calculated_price);
  working.name != version.name
    || working.category_id != version.category_id
    || !same_price(final_price, version.price.unwrap_or(0.0))
    || working_lines.len() != version_lines.len()
    || working_lines
      .iter()
      .zip(version_lines)
      .any(|(a, b)| a.0 != b.0 || a.1 != b.1 || a.2 != b.2 || !same_price(a.3, b.3))
}

/// SQL value: sum of labour duration × quantity of service `service` (an SQL
/// value too), in minutes.
pub(crate) fn labour_minutes_sql(service: &str) -> String {
  format!(
    "(SELECT COALESCE(SUM(COALESCE(labour.duration, 0) * line.quantity), 0)
      FROM junc_service_labour AS line JOIN labour ON labour.id = line.labour_id
      WHERE line.service_id = {service})"
  )
}

/// Opens database with foreign keys enforced (SQLite turns them off for each
/// new connection).
pub(crate) fn open() -> Result<Connection, String> {
  let connection = sql(Connection::open("soteria-db"))?;
  sql(connection.pragma_update(None, "foreign_keys", true))?;
  Ok(connection)
}

pub(crate) fn in_transaction<T>(
  work: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
  let mut connection = open()?;
  let transaction = sql(connection.transaction())?;
  let value = work(&transaction)?;
  sql(transaction.commit())?;
  Ok(value)
}

fn not_working_copy(id: i64) -> String {
  format!("Service {id} is not a working copy")
}

pub(crate) fn sql<T>(result: rusqlite::Result<T>) -> Result<T, String> {
  result.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::service_migration::refreeze_assembly_prices;

  /// In-memory database with real schema and test data: services 1 to 5 are
  /// published, each with v1 (rows 6 to 10).
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .pragma_update(None, "foreign_keys", true)
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/data_test.sql"))
      .unwrap();
    connection
  }

  fn one(connection: &Connection, id: i64) -> CompleteService {
    read(connection, id).unwrap().unwrap()
  }

  fn line(id: i64, quantity: i64) -> ServiceLineInput {
    ServiceLineInput { id, quantity }
  }

  /// Input for service 1 as stored: labour 1, item 1, assembly 1.
  fn brake_input(connection: &Connection) -> CompleteServiceInput {
    CompleteServiceInput {
      service: one(connection, 1).service,
      labours: vec![line(1, 1)],
      items: vec![line(1, 1)],
      assemblies: vec![line(1, 1)],
    }
  }

  fn changed_after(edit: impl FnOnce(&Connection, &mut CompleteServiceInput)) -> bool {
    let connection = seeded();
    let mut input = brake_input(&connection);
    edit(&connection, &mut input);
    update(&connection, input).unwrap();
    one(&connection, 1).has_unpublished_changes
  }

  #[test]
  fn reads_working_copies_with_calculated_values() {
    let connection = seeded();
    let count: i64 = connection
      .query_row(
        "SELECT COUNT(*) FROM service WHERE version_of IS NULL",
        (),
        |row| row.get(0),
      )
      .unwrap();
    assert_eq!(count, 17);

    let brake = one(&connection, 1);
    assert!((brake.calculated_price - 484.98).abs() < PRICE_EPSILON);
    assert_eq!(brake.duration, 90);
    assert_eq!(brake.current_version, Some(1));
    assert!((brake.current_price.unwrap() - 484.98).abs() < PRICE_EPSILON);
    assert!(!brake.has_unpublished_changes);
    // A version is not a working copy.
    assert!(read(&connection, 6).unwrap().is_none());
  }

  /// Test data has one service in each state (SS-247).
  #[test]
  fn test_data_covers_each_state() {
    let connection = seeded();

    let draft = one(&connection, 11);
    assert_eq!(draft.service.status_id, STATUS_DRAFT);
    assert_eq!(draft.current_version, None);

    // Archived, then restored: a draft that keeps its v1 (SS-245 state).
    let restored = one(&connection, 19);
    assert_eq!(restored.service.status_id, STATUS_DRAFT);
    assert_eq!(restored.current_version, Some(1));

    assert_eq!(one(&connection, 12).service.status_id, STATUS_ARCHIVED);

    // 2 versions and a manual price, same as v2.
    let inspection = one(&connection, 14);
    assert_eq!(inspection.service.status_id, STATUS_PUBLISHED);
    assert_eq!(inspection.current_version, Some(2));
    assert!(!inspection.has_unpublished_changes);

    assert!(one(&connection, 17).has_unpublished_changes);
  }

  #[test]
  fn counts_only_changes_that_web_side_sees() {
    assert!(changed_after(
      |_, input| input.service.name = "Brake job".into()
    ));
    assert!(changed_after(|_, input| input.service.category_id = Some(1)));
    assert!(changed_after(|_, input| input.service.price = Some(400.0)));
    assert!(changed_after(|_, input| input.labours[0].quantity = 2));
    assert!(changed_after(|_, input| input.items.clear()));
    assert!(changed_after(|connection, _| {
      connection
        .execute("UPDATE labour SET price = 99.0 WHERE id = 1", ())
        .unwrap();
    }));

    assert!(!changed_after(
      |_, input| input.service.description = Some("New text".into())
    ));
    assert!(!changed_after(
      |_, input| input.service.notes_internal = Some("Note".into())
    ));
    assert!(!changed_after(
      |_, input| input.service.employee_id = Some(1)
    ));
  }

  #[test]
  fn creates_a_draft_and_publishes_it() {
    let connection = seeded();
    let service = Service {
      id: 0,
      name: "Wheel alignment".into(),
      description: None,
      category_id: None,
      employee_id: None,
      status_id: STATUS_PUBLISHED, // ignored
      price: None,
      notes_internal: None,
      version_of: None,
      version_number: None,
      published_on: None,
    };
    let id = create(
      &connection,
      CompleteServiceInput {
        service,
        labours: vec![],
        items: vec![line(2, 3)],
        assemblies: vec![],
      },
    )
    .unwrap();
    let draft = one(&connection, id);
    assert_eq!(draft.service.status_id, STATUS_DRAFT);
    assert!(!draft.has_unpublished_changes);

    // Publish needs a labour line.
    assert!(publish(&connection, id).is_err());

    let mut input = CompleteServiceInput {
      service: draft.service,
      labours: vec![line(2, 1)],
      items: vec![line(2, 3)],
      assemblies: vec![],
    };
    input.service.price = None;
    update(&connection, input).unwrap();
    let version = publish(&connection, id).unwrap().unwrap();

    let published = one(&connection, id);
    assert_eq!(published.service.status_id, STATUS_PUBLISHED);
    assert_eq!(published.current_version, Some(1));
    assert!(published.current_published_on.is_some());
    // 39.99 labour + 3 × 49.99 oil.
    assert!((published.current_price.unwrap() - 189.96).abs() < PRICE_EPSILON);
    let frozen: f64 = connection
      .query_row(
        "SELECT unit_price FROM junc_service_item WHERE service_id = ?1",
        (version,),
        |row| row.get(0),
      )
      .unwrap();
    assert!((frozen - 49.99).abs() < PRICE_EPSILON);

    // Nothing changed: no new version.
    assert_eq!(publish(&connection, id).unwrap(), None);
  }

  /// An assembly without a manual price counts at its calculated price, in
  /// working copy and in frozen version.
  #[test]
  fn assembly_without_manual_price_uses_calculated_price() {
    let connection = seeded();
    // Wiper Service Kit: 1 × Wiper Blade Pair at 24.99.
    connection
      .execute("UPDATE assembly SET price = NULL WHERE id = 6", ())
      .unwrap();
    let service = Service {
      name: "Wiper service".into(),
      ..Default::default()
    };
    let id = create(
      &connection,
      CompleteServiceInput {
        service,
        labours: vec![line(6, 1)],
        items: vec![],
        assemblies: vec![line(6, 2)],
      },
    )
    .unwrap();

    let draft = one(&connection, id);
    assert!((draft.assemblies[0].effective_price - 24.99).abs() < PRICE_EPSILON);
    // 49.99 labour + 2 × 24.99
    assert!((draft.calculated_price - 99.97).abs() < PRICE_EPSILON);

    let version = publish(&connection, id).unwrap().unwrap();
    let (frozen, final_price): (f64, f64) = connection
      .query_row(
        "SELECT line.unit_price, service.price
         FROM junc_service_assembly AS line JOIN service ON service.id = line.service_id
         WHERE line.service_id = ?1",
        (version,),
        |row| Ok((row.get(0)?, row.get(1)?)),
      )
      .unwrap();
    assert!((frozen - 24.99).abs() < PRICE_EPSILON);
    assert!((final_price - 99.97).abs() < PRICE_EPSILON);
    assert!(!one(&connection, id).has_unpublished_changes);
  }

  /// SS-210: a version frozen before calculated assembly prices (kit at $0)
  /// gets calculated price at upgrade, and its service has no unpublished
  /// changes. A second start changes nothing.
  #[test]
  fn upgrade_refreezes_old_zero_assembly_line() {
    let connection = seeded();
    connection
      .execute("UPDATE assembly SET price = NULL WHERE id = 6", ())
      .unwrap();
    let service = Service {
      name: "Wiper service".into(),
      ..Default::default()
    };
    let id = create(
      &connection,
      CompleteServiceInput {
        service,
        labours: vec![line(6, 1)],
        items: vec![],
        assemblies: vec![line(6, 2)],
      },
    )
    .unwrap();
    let version = publish(&connection, id).unwrap().unwrap();
    // As old freeze stored it: kit at 0, final price = labour only.
    connection
      .execute_batch(&format!(
        "UPDATE junc_service_assembly SET unit_price = 0 WHERE service_id = {version};
         UPDATE service SET price = 49.99 WHERE id = {version};"
      ))
      .unwrap();
    assert!(one(&connection, id).has_unpublished_changes);

    assert_eq!(refreeze_assembly_prices(&connection).unwrap(), 1);
    let frozen = |connection: &Connection| -> (f64, f64) {
      connection
        .query_row(
          "SELECT line.unit_price, service.price
           FROM junc_service_assembly AS line JOIN service ON service.id = line.service_id
           WHERE line.service_id = ?1",
          (version,),
          |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    };
    let (unit_price, final_price) = frozen(&connection);
    assert!((unit_price - 24.99).abs() < PRICE_EPSILON);
    assert!((final_price - 99.97).abs() < PRICE_EPSILON);
    assert!(!one(&connection, id).has_unpublished_changes);

    connection
      .execute("UPDATE item SET price = 30.0 WHERE id = 11", ())
      .unwrap();
    assert_eq!(refreeze_assembly_prices(&connection).unwrap(), 0);
    assert_eq!(frozen(&connection), (unit_price, final_price));
  }

  #[test]
  fn publish_after_change_makes_next_version() {
    let connection = seeded();
    let mut input = brake_input(&connection);
    input.service.price = Some(450.0);
    update(&connection, input).unwrap();
    assert!(one(&connection, 1).has_unpublished_changes);

    publish(&connection, 1).unwrap().unwrap();
    let after = one(&connection, 1);
    assert_eq!(after.current_version, Some(2));
    assert!((after.current_price.unwrap() - 450.0).abs() < PRICE_EPSILON);
    assert!(!after.has_unpublished_changes);
  }

  /// SS-264: a line of an archived labour, item or assembly blocks publish.
  #[test]
  fn archived_line_blocks_publish() {
    let connection = seeded();
    let mut input = brake_input(&connection);
    input.service.price = Some(450.0);
    update(&connection, input).unwrap();
    let versions = |connection: &Connection| {
      connection
        .query_row(
          "SELECT COUNT(*) FROM service WHERE version_of = 1",
          (),
          |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    let before = versions(&connection);
    for table in ["labour", "item", "assembly"] {
      let archive = format!("UPDATE {table} SET archived = 1 WHERE id = 1");
      connection.execute(&archive, ()).unwrap();
      assert_eq!(
        publish(&connection, 1).unwrap_err(),
        ARCHIVED_LINES,
        "{table}"
      );
      let restore = format!("UPDATE {table} SET archived = 0 WHERE id = 1");
      connection.execute(&restore, ()).unwrap();
    }
    assert_eq!(versions(&connection), before);
    assert!(publish(&connection, 1).unwrap().is_some());
  }

  #[test]
  fn notes_save_alone_and_stay_out_of_versions() {
    let connection = seeded();
    update_notes(&connection, 1, Some("  Check rotors  ".into())).unwrap();
    let brake = one(&connection, 1);
    assert_eq!(
      brake.service.notes_internal.as_deref(),
      Some("Check rotors")
    );
    assert!(!brake.has_unpublished_changes);

    // Notes stay on working copy: a new version has none.
    let mut input = brake_input(&connection);
    input.service.price = Some(450.0);
    update(&connection, input).unwrap();
    let version = publish(&connection, 1).unwrap().unwrap();
    let notes: Option<String> = connection
      .query_row(
        "SELECT notes_internal FROM service WHERE id = ?1",
        (version,),
        |row| row.get(0),
      )
      .unwrap();
    assert_eq!(notes, None);

    // Empty text clears notes; a version cannot get notes.
    update_notes(&connection, 1, Some("   ".into())).unwrap();
    assert_eq!(one(&connection, 1).service.notes_internal, None);
    assert!(update_notes(&connection, version, Some("x".into())).is_err());
  }

  #[test]
  fn deletes_only_a_never_published_draft() {
    let connection = seeded();
    let mut input = brake_input(&connection);
    input.service.name = "Spare draft".into();
    let draft = create(&connection, input).unwrap();
    delete_draft(&connection, draft).unwrap();
    assert!(read(&connection, draft).unwrap().is_none());
    let lines: i64 = connection
      .query_row(
        "SELECT COUNT(*) FROM junc_service_labour WHERE service_id = ?1",
        (draft,),
        |row| row.get(0),
      )
      .unwrap();
    assert_eq!(lines, 0);

    // Published service: refused.
    assert!(delete_draft(&connection, 1).is_err());
    // Restored draft with version history: refused.
    set_status(&connection, 1, &[STATUS_PUBLISHED], STATUS_ARCHIVED).unwrap();
    set_status(&connection, 1, &[STATUS_ARCHIVED], STATUS_DRAFT).unwrap();
    assert!(delete_draft(&connection, 1).is_err());
  }

  #[test]
  fn archives_and_restores() {
    let connection = seeded();
    set_status(
      &connection,
      1,
      &[STATUS_DRAFT, STATUS_PUBLISHED],
      STATUS_ARCHIVED,
    )
    .unwrap();
    assert_eq!(one(&connection, 1).service.status_id, STATUS_ARCHIVED);
    assert!(publish(&connection, 1).is_err());

    set_status(&connection, 1, &[STATUS_ARCHIVED], STATUS_DRAFT).unwrap();
    assert_eq!(one(&connection, 1).service.status_id, STATUS_DRAFT);
    // Restore works only on an archived service.
    assert!(set_status(&connection, 1, &[STATUS_ARCHIVED], STATUS_DRAFT).is_err());
  }

  #[test]
  fn lists_versions_newest_first() {
    let connection = seeded();
    let inspection = versions(&connection, 14).unwrap();
    let numbers: Vec<(i64, i64, bool)> = inspection
      .iter()
      .map(|version| (version.id, version.version_number, version.is_newest))
      .collect();
    assert_eq!(numbers, vec![(16, 2, true), (15, 1, false)]);
    assert_eq!(inspection[0].published_on.as_deref(), Some("2026-11-15"));
    assert!((inspection[1].price.unwrap() - 120.0).abs() < PRICE_EPSILON);

    // Never published: no versions. A version has no versions of its own.
    assert!(versions(&connection, 11).unwrap().is_empty());
    assert!(versions(&connection, 15).is_err());
  }

  #[test]
  fn restores_version_lines_into_working_copy() {
    let connection = seeded();
    update_notes(&connection, 14, Some("Keep me".into())).unwrap();
    restore_version(&connection, 14, 1).unwrap();

    let restored = one(&connection, 14);
    let labours: Vec<(i64, i64)> = restored
      .labours
      .iter()
      .map(|line| (line.labour.id, line.quantity))
      .collect();
    assert_eq!(labours, vec![(5, 1)]);
    assert!(restored.items.is_empty() && restored.assemblies.is_empty());
    assert_eq!(
      restored.service.description.as_deref(),
      Some("Engine tune-up")
    );
    // v1 price was its line total; it still comes back as manual price.
    assert_eq!(restored.service.price, Some(120.0));
    assert_eq!(restored.service.status_id, STATUS_PUBLISHED);
    assert_eq!(restored.service.notes_internal.as_deref(), Some("Keep me"));
    assert!(restored.has_unpublished_changes);
    // Version itself does not change.
    assert_eq!(line_keys(&connection, 15, true).unwrap().len(), 1);

    // A manual price comes back as manual price.
    let mut input = brake_input(&connection);
    input.service.price = Some(450.0);
    update(&connection, input).unwrap();
    publish(&connection, 1).unwrap().unwrap();
    let mut input = brake_input(&connection);
    input.service.price = None;
    input.items.clear();
    update(&connection, input).unwrap();
    restore_version(&connection, 1, 2).unwrap();
    let brake = one(&connection, 1);
    assert_eq!(brake.service.price, Some(450.0));
    assert_eq!(brake.items.len(), 1);
    assert!(!brake.has_unpublished_changes);
  }

  #[test]
  fn restore_of_missing_version_fails() {
    let connection = seeded();
    assert!(restore_version(&connection, 14, 9).is_err());
    // Service 2 has only v1.
    assert!(restore_version(&connection, 2, 2).is_err());
    // A version is not a working copy.
    assert!(restore_version(&connection, 15, 1).is_err());
    // Archived service 12 has v1, but is refused.
    assert!(restore_version(&connection, 12, 1).is_err());
    assert_eq!(one(&connection, 14).labours.len(), 2);
  }

  /// SS-266: newest version of a published service, found from its working
  /// copy or any version; none for a draft or an archived service.
  #[test]
  fn finds_newest_published_version() {
    let connection = seeded();
    // Service 14 has v1 (15) and v2 (16).
    for id in [14, 15, 16] {
      assert_eq!(newest_published_version(&connection, id).unwrap(), Some(16));
    }
    // Draft 11 has no version; archived 12 and restored draft 19 have v1.
    for id in [11, 12, 19, 9999] {
      assert_eq!(newest_published_version(&connection, id).unwrap(), None);
    }
  }

  #[test]
  fn rejects_bad_input() {
    let connection = seeded();
    let bad = |edit: fn(&mut CompleteServiceInput)| {
      let mut input = brake_input(&connection);
      edit(&mut input);
      validate(&input).is_err()
    };
    assert!(bad(|input| input.service.name = "  ".into()));
    assert!(bad(|input| input.service.price = Some(-1.0)));
    assert!(bad(|input| input.items[0].quantity = 0));
    assert!(bad(|input| input
      .labours
      .push(ServiceLineInput { id: 1, quantity: 2 })));

    // A version cannot be updated.
    let mut input = brake_input(&connection);
    input.service.id = 6;
    assert!(update(&connection, input).is_err());
  }
}
