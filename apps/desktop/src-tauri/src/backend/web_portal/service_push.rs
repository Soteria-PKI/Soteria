//! Sends services to web portal after publish, archive and restore (Q43, Q55).
//!
//! `service.web_sent_version_id` of a working copy is "sent" mark: each
//! local change empties it in its own transaction, and a send that works sets
//! it to version id that was sent. A service is unsent when its mark is empty
//! and it has a version. Without web settings nothing is sent, so first sync
//! after setup sends every service that has a version.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use super::{UNREACHABLE, WebPortalClient};
use crate::backend::db::service_migration::{STATUS_PUBLISHED, STATUS_VERSION};
use crate::backend::db::tables::complete_service::{labour_minutes_sql, open, sql};

/// Web default for a service without labour time (Q56).
const DEFAULT_DURATION: i64 = 60;

/// Longest duration that web portal accepts (one day).
const MAX_DURATION: i64 = 1440;

/// Body of `PUT /api/desktop/services/{desktop_service_id}`: newest version
/// of a working copy.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicePush {
  pub name: String,
  pub description: Option<String>,
  pub category_name: Option<String>,
  pub duration_minutes: i64,
  pub price: f64,
  pub desktop_version_id: i64,
  pub version_number: i64,
  /// Working copy is published; archived or draft hides it on web.
  pub published: bool,
}

/// Body for working copy `id`, or `None` when it has no version (web has no
/// row for a service that was never published).
///
/// # Errors
///
/// Fails when database cannot be read.
pub(crate) fn service_push(
  connection: &Connection,
  id: i64,
) -> Result<Option<ServicePush>, String> {
  sql(
    connection
      .query_row(
        &format!(
          "SELECT version.name, version.description, category.name, {minutes},
             COALESCE(version.price, 0), version.id, version.version_number, working.status_id
           FROM service AS working
           JOIN service AS version
             ON version.version_of = working.id AND version.status_id = {STATUS_VERSION}
           LEFT JOIN category ON category.id = version.category_id
           WHERE working.id = ?1 AND working.version_of IS NULL
           ORDER BY version.version_number DESC LIMIT 1",
          minutes = labour_minutes_sql("version.id")
        ),
        (id,),
        |row| {
          let minutes: i64 = row.get(3)?;
          Ok(ServicePush {
            name: row.get(0)?,
            description: row.get(1)?,
            category_name: row.get(2)?,
            duration_minutes: if minutes <= 0 {
              DEFAULT_DURATION
            } else {
              minutes.min(MAX_DURATION)
            },
            price: row.get(4)?,
            desktop_version_id: row.get(5)?,
            version_number: row.get(6)?,
            published: row.get::<_, i64>(7)? == STATUS_PUBLISHED,
          })
        },
      )
      .optional(),
  )
}

/// Empties "sent" mark of working copy `id`. Call it in transaction of change.
///
/// # Errors
///
/// Fails when database cannot be written.
pub(crate) fn mark_unsent(connection: &Connection, id: i64) -> Result<(), String> {
  sql(connection.execute(
    "UPDATE service SET web_sent_version_id = NULL WHERE id = ?1",
    (id,),
  ))?;
  Ok(())
}

/// Working copies that web portal does not have in their last state, by id.
///
/// # Errors
///
/// Fails when database cannot be read.
pub(crate) fn unsent_services(connection: &Connection) -> Result<Vec<i64>, String> {
  sql(
    connection
      .prepare(&format!(
        "SELECT id FROM service AS working
         WHERE version_of IS NULL AND web_sent_version_id IS NULL
           AND EXISTS (SELECT 1 FROM service AS version
                       WHERE version.version_of = working.id AND version.status_id = {STATUS_VERSION})
         ORDER BY id"
      ))
      .and_then(|mut statement| {
        statement
          .query_map((), |row| row.get(0))?
          .collect::<rusqlite::Result<_>>()
      }),
  )
}

/// Sends working copy `id` and sets its "sent" mark when web accepts it.
/// Nothing is sent for a service without version.
///
/// `&mut` because a shared `&Connection` cannot be held across a wait.
///
/// # Errors
///
/// Fails as [`WebPortalClient::push_service`], or when database cannot be
/// read or written; mark stays empty.
pub(crate) async fn push_one(
  client: &WebPortalClient,
  connection: &mut Connection,
  id: i64,
) -> Result<(), String> {
  let Some(body) = service_push(connection, id)? else {
    return Ok(());
  };
  client.push_service(id, &body).await?;
  mark_sent(connection, id, &body)
}

/// Sets "sent" mark of working copy `id` to version of `body`, only when
/// service still is what `body` sent: same newest version and same published
/// state. A change during send keeps mark empty.
///
/// # Errors
///
/// Fails when database cannot be written.
fn mark_sent(connection: &Connection, id: i64, body: &ServicePush) -> Result<(), String> {
  sql(connection.execute(
    &format!(
      "UPDATE service SET web_sent_version_id = ?1
       WHERE id = ?2 AND (status_id = {STATUS_PUBLISHED}) = ?3
         AND ?1 = (SELECT version.id FROM service AS version
                   WHERE version.version_of = ?2 AND version.status_id = {STATUS_VERSION}
                   ORDER BY version.version_number DESC LIMIT 1)"
    ),
    (body.desktop_version_id, id, body.published),
  ))?;
  Ok(())
}

/// Sends each service of [`unsent_services`] (each sync, Q55). A service that
/// web portal refuses stays unsent and next one is sent; sending stops when
/// web portal cannot be reached.
///
/// Returns error of first refused service, or `None`.
///
/// # Errors
///
/// Fails with [`UNREACHABLE`], or when database cannot be read.
pub async fn push_unsent(
  client: &WebPortalClient,
  connection: &mut Connection,
) -> Result<Option<String>, String> {
  let mut refused = None;
  for id in unsent_services(connection)? {
    match push_one(client, connection, id).await {
      Ok(()) => {}
      Err(error) if error == UNREACHABLE => return Err(error),
      Err(error) => {
        refused.get_or_insert(error);
      }
    }
  }
  Ok(refused)
}

/// Sends working copy `id` after a local change, when web portal is set up.
/// A failure is not returned: local change is done (Q55) and service stays
/// unsent for next sync.
pub(crate) async fn push_after_change(id: i64) {
  let Ok(mut connection) = open() else {
    return;
  };
  if let Ok(Some(client)) = WebPortalClient::from_database(&connection) {
    // Error stays visible through mark; sync shows it in its Banner.
    let _ = push_one(&client, &mut connection, id).await;
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::tables::complete_service::STATUS_ARCHIVED;

  /// Real schema and test data: services 1 to 5 published with v1 (rows 6 to
  /// 10), 11 a draft, 12 archived, 14 with v1 and v2 (16), 19 restored.
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .execute_batch(include_str!("../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    connection
  }

  fn push(connection: &Connection, id: i64) -> ServicePush {
    service_push(connection, id).unwrap().unwrap()
  }

  fn closed_port_client() -> WebPortalClient {
    WebPortalClient::new(&super::super::closed_port_address(), "key")
  }

  fn mark(connection: &Connection, id: i64) -> Option<i64> {
    connection
      .query_row(
        "SELECT web_sent_version_id FROM service WHERE id = ?1",
        (id,),
        |row| row.get(0),
      )
      .unwrap()
  }

  #[test]
  fn mark_is_set_only_when_service_is_still_what_was_sent() {
    let connection = seeded();
    let body = push(&connection, 1);
    mark_sent(&connection, 1, &body).unwrap();
    assert_eq!(mark(&connection, 1), Some(6));

    // Archived during send.
    mark_unsent(&connection, 1).unwrap();
    connection
      .execute(
        "UPDATE service SET status_id = ?1 WHERE id = 1",
        (STATUS_ARCHIVED,),
      )
      .unwrap();
    mark_sent(&connection, 1, &body).unwrap();
    assert_eq!(mark(&connection, 1), None);

    // Published again during send: v1 (row 15) becomes newest.
    let body = push(&connection, 14);
    connection
      .execute("UPDATE service SET version_number = 3 WHERE id = 15", ())
      .unwrap();
    mark_sent(&connection, 14, &body).unwrap();
    assert_eq!(mark(&connection, 14), None);
  }

  #[test]
  fn builds_body_from_newest_version() {
    let connection = seeded();
    let brake = push(&connection, 1);
    assert_eq!(brake.desktop_version_id, 6);
    assert_eq!(brake.version_number, 1);
    assert_eq!(brake.duration_minutes, 90);
    assert!((brake.price - 484.98).abs() < 0.005);
    assert!(brake.published);

    let inspection = push(&connection, 14);
    assert_eq!(
      (inspection.desktop_version_id, inspection.version_number),
      (16, 2)
    );

    let json = serde_json::to_value(&brake).unwrap();
    for key in [
      "name",
      "description",
      "categoryName",
      "durationMinutes",
      "price",
      "desktopVersionId",
      "versionNumber",
      "published",
    ] {
      assert!(json.get(key).is_some(), "{key}");
    }
  }

  #[test]
  fn category_name_comes_from_category_table() {
    let connection = seeded();
    connection
      .execute("UPDATE service SET category_id = 1 WHERE id = 6", ())
      .unwrap();
    let name: String = connection
      .query_row("SELECT name FROM category WHERE id = 1", (), |row| {
        row.get(0)
      })
      .unwrap();
    assert_eq!(push(&connection, 1).category_name, Some(name));
  }

  #[test]
  fn hidden_when_not_published_and_none_without_version() {
    let connection = seeded();
    assert!(!push(&connection, 12).published);
    assert!(!push(&connection, 19).published);
    assert!(service_push(&connection, 11).unwrap().is_none());
    // A version is not a working copy.
    assert!(service_push(&connection, 6).unwrap().is_none());
  }

  #[test]
  fn duration_without_labour_time_is_60_and_capped_at_one_day() {
    let connection = seeded();
    connection
      .execute(
        "UPDATE labour SET duration = 0 WHERE id IN
           (SELECT labour_id FROM junc_service_labour WHERE service_id = 6)",
        (),
      )
      .unwrap();
    assert_eq!(push(&connection, 1).duration_minutes, 60);

    connection
      .execute(
        "UPDATE labour SET duration = 600 WHERE id IN
           (SELECT labour_id FROM junc_service_labour WHERE service_id = 6)",
        (),
      )
      .unwrap();
    connection
      .execute(
        "UPDATE junc_service_labour SET quantity = 5 WHERE service_id = 6",
        (),
      )
      .unwrap();
    assert_eq!(push(&connection, 1).duration_minutes, 1440);
  }

  #[test]
  fn unsent_lists_services_with_a_version_and_empty_mark() {
    let connection = seeded();
    let unsent = unsent_services(&connection).unwrap();
    for id in [1, 12, 14, 19] {
      assert!(unsent.contains(&id), "{id}");
    }
    // Never published draft, and versions.
    for id in [11, 6, 16] {
      assert!(!unsent.contains(&id), "{id}");
    }

    connection
      .execute(
        "UPDATE service SET web_sent_version_id = 6 WHERE id = 1",
        (),
      )
      .unwrap();
    assert!(!unsent_services(&connection).unwrap().contains(&1));
    mark_unsent(&connection, 1).unwrap();
    assert!(unsent_services(&connection).unwrap().contains(&1));
  }

  #[test]
  fn failed_send_keeps_service_unsent() {
    let mut connection = seeded();
    let client = closed_port_client();

    let one = tauri::async_runtime::block_on(push_one(&client, &mut connection, 1));
    assert_eq!(one.unwrap_err(), UNREACHABLE);
    let all = tauri::async_runtime::block_on(push_unsent(&client, &mut connection));
    assert_eq!(all.unwrap_err(), UNREACHABLE, "unreachable stops sync");

    assert!(unsent_services(&connection).unwrap().contains(&1));
  }

  #[test]
  fn service_without_version_is_not_sent() {
    let mut connection = seeded();
    // Closed port: a send would fail, so Ok means nothing was sent.
    let result =
      tauri::async_runtime::block_on(push_one(&closed_port_client(), &mut connection, 11));
    assert!(result.is_ok());
  }
}
