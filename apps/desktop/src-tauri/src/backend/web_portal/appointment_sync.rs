//! Sync with web portal (Q43, Q48, Q55): sends unsent services, then copies
//! approved, rejected and cancelled web appointments and their customers.
//! Appointments page runs it when it opens, with Refresh and Try again, and
//! after Save in Web connection dialog (Q60), then reads appointments as
//! before (service orders are made there).
//!
//! `shop_settings.web_cursor` is `now` of last feed that was saved; next pull
//! asks for changes since one minute before it, and an update by
//! `web_appointment_id` makes repeats harmless.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{WebPortalClient, push_unsent};
use crate::backend::db::tables::complete_service::sql;
use crate::backend::db::tables::complete_service_order::{STATUS_ARCHIVED, STATUS_WAITING};

/// Answer of `GET /api/desktop/appointments`.
#[derive(Debug, Deserialize)]
pub struct AppointmentFeed {
  pub appointments: Vec<FeedAppointment>,
  /// Time of web portal when it answered (RFC 3339 UTC): next cursor.
  pub now: String,
}

/// One appointment of [`AppointmentFeed`].
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedAppointment {
  pub id: i64,
  /// For example `RDV-000001`.
  pub appointment_number: String,
  /// `approved`, `rejected` or `cancelled`.
  pub status: String,
  /// RFC 3339 UTC.
  pub date_occurring: String,
  /// Booked service version of desktop; `None` for a service made on web.
  pub desktop_version_id: Option<i64>,
  pub customer: FeedCustomer,
}

/// Customer of a [`FeedAppointment`]. Email is web key of a customer.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedCustomer {
  pub name: String,
  pub email: String,
  pub phone_number: Option<String>,
}

/// State of web sync for Appointments page header.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WebSyncStatus {
  /// Web address and key are saved.
  pub set_up: bool,
  /// Local time of last sync that worked, `YYYY-MM-DD HH:MM`; `None` before
  /// first one.
  pub last_sync: Option<String>,
  /// Reason last sync failed, for "Could not reach the web portal:
  /// <reason>."; `None` after a sync that worked.
  pub last_error: Option<String>,
}

/// Reads [`WebSyncStatus`] from shop settings.
///
/// # Errors
///
/// Fails when database cannot be read.
pub fn read_status(connection: &Connection) -> Result<WebSyncStatus, String> {
  let set_up = WebPortalClient::from_database(connection)?.is_some();
  sql(connection.query_row(
    "SELECT web_last_sync, web_last_error FROM shop_settings WHERE id = 1",
    (),
    |row| {
      Ok(WebSyncStatus {
        set_up,
        last_sync: row.get(0)?,
        last_error: row.get(1)?,
      })
    },
  ))
}

/// Runs one sync and returns status after it. Not set up: nothing is sent or
/// written. A failure of web portal or of its data is saved as
/// `web_last_error` and returned in status (not as `Err`); cursor and
/// appointments stay as they were.
///
/// # Errors
///
/// Fails only when shop settings cannot be read or written.
pub async fn sync(connection: &mut Connection) -> Result<WebSyncStatus, String> {
  let Some(client) = WebPortalClient::from_database(connection)? else {
    return read_status(connection);
  };
  match pull(&client, connection).await {
    Ok(None) => {}
    Ok(Some(error)) | Err(error) => {
      sql(connection.execute(
        "UPDATE shop_settings SET web_last_error = ?1 WHERE id = 1",
        (error,),
      ))?;
    }
  }
  read_status(connection)
}

/// Sends unsent services, then saves feed since cursor in one transaction.
/// Returns error of first service that web portal refused, or `None`; such a
/// service stays unsent and pull still runs.
///
/// # Errors
///
/// Fails as [`push_unsent`] or [`WebPortalClient::appointments`], or when
/// database cannot be written; transaction is then rolled back.
async fn pull(
  client: &WebPortalClient,
  connection: &mut Connection,
) -> Result<Option<String>, String> {
  let refused = push_unsent(client, connection).await?;
  let since = since(connection)?;
  let feed = client.appointments(since.as_deref()).await?;

  // Write lock from start: a local change in between can't make commit fail.
  let transaction = sql(connection.transaction_with_behavior(TransactionBehavior::Immediate))?;
  apply_feed(&transaction, &feed)?;
  sql(transaction.commit())?;
  Ok(refused)
}

/// Cursor minus one minute, in UTC with `Z` (a `+` would break query), or
/// `None` before first sync.
///
/// # Errors
///
/// Fails when database cannot be read.
fn since(connection: &Connection) -> Result<Option<String>, String> {
  sql(connection.query_row(
    "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', web_cursor, '-1 minute')
     FROM shop_settings WHERE id = 1",
    (),
    |row| row.get(0),
  ))
}

/// Saves each appointment of `feed`, then cursor and time of sync, and clears
/// last error.
///
/// # Errors
///
/// Fails when database cannot be written, or when a date is not RFC 3339.
pub(crate) fn apply_feed(connection: &Connection, feed: &AppointmentFeed) -> Result<(), String> {
  for appointment in &feed.appointments {
    apply_appointment(connection, appointment)?;
  }
  sql(connection.execute(
    "UPDATE shop_settings SET web_cursor = ?1,
       web_last_sync = strftime('%Y-%m-%d %H:%M', 'now', 'localtime'), web_last_error = NULL
     WHERE id = 1",
    (&feed.now,),
  ))?;
  Ok(())
}

/// Inserts or updates appointment with web id of `item`. Date and time are
/// local to this computer. A rejected or cancelled one leaves calendar, and
/// its order goes to "Archivé" while still "En attente" (Q49). Only an insert
/// marks it new (SS-279); an update keeps `is_new` as it is, except a
/// rejected or cancelled one is no longer new.
fn apply_appointment(connection: &Connection, item: &FeedAppointment) -> Result<(), String> {
  let customer_id = customer_for(connection, &item.customer)?;
  let approved = item.status == "approved";
  let number = appointment_number(&item.appointment_number);
  let existing: Option<i64> = sql(
    connection
      .query_row(
        "SELECT id FROM appointment WHERE web_appointment_id = ?1",
        (item.id,),
        |row| row.get(0),
      )
      .optional(),
  )?;

  // Unknown service id becomes empty (foreign key); read_appointments makes no
  // order for it.
  let id = match existing {
    Some(id) => {
      sql(connection.execute(
        "UPDATE appointment SET appointment_number = ?1,
           date_occurring = date(?2, 'localtime'), time_occurring = strftime('%H:%M', ?2, 'localtime'),
           service_id = (SELECT id FROM service WHERE id = ?3), customer_id = ?4, approved = ?5,
           is_new = is_new AND ?5
         WHERE id = ?6",
        (
          number,
          &item.date_occurring,
          item.desktop_version_id,
          customer_id,
          approved,
          id,
        ),
      ))?;
      id
    }
    None => {
      sql(connection.execute(
        "INSERT INTO appointment (appointment_number, date_taken, date_occurring, time_occurring,
           service_id, customer_id, approved, web_appointment_id, is_new)
         VALUES (?1, date('now', 'localtime'), date(?2, 'localtime'), strftime('%H:%M', ?2, 'localtime'),
           (SELECT id FROM service WHERE id = ?3), ?4, ?5, ?6, 1)",
        (
          number,
          &item.date_occurring,
          item.desktop_version_id,
          customer_id,
          approved,
          item.id,
        ),
      ))?;
      connection.last_insert_rowid()
    }
  };

  if !approved {
    // Both statuses hold no stock, so no stock moves.
    sql(connection.execute(
      "UPDATE service_order SET status_id = ?1
       WHERE status_id = ?2 AND id = (SELECT service_order_id FROM appointment WHERE id = ?3)",
      (STATUS_ARCHIVED, STATUS_WAITING, id),
    ))?;
  }
  Ok(())
}

/// Desktop customer with same email (case ignored), else a new one.
fn customer_for(connection: &Connection, customer: &FeedCustomer) -> Result<i64, String> {
  let existing: Option<i64> = sql(
    connection
      .query_row(
        "SELECT id FROM customer WHERE lower(email) = lower(?1) ORDER BY id LIMIT 1",
        (customer.email.trim(),),
        |row| row.get(0),
      )
      .optional(),
  )?;
  if let Some(id) = existing {
    return Ok(id);
  }

  sql(connection.execute(
    "INSERT INTO customer (date_created, name, email, phone_number)
     VALUES (date('now', 'localtime'), ?1, ?2, ?3)",
    (
      &customer.name,
      customer.email.trim(),
      &customer.phone_number,
    ),
  ))?;
  Ok(connection.last_insert_rowid())
}

/// Numeric part of a web number (Q53): `RDV-000001` -> 1.
fn appointment_number(number: &str) -> Option<i64> {
  let digits = number.rsplit_once('-').map_or(number, |(_, digits)| digits);
  digits.parse().ok()
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::backend::db::tables::complete_appointment::create_service_orders;
  use crate::backend::db::tables::complete_service_order::STATUS_IN_PROGRESS;

  /// Real schema and test data, foreign keys on as in app. Customer 1 is
  /// `jean.tremblay@example.com`; services 6 to 10 are v1 versions.
  fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection
      .pragma_update(None, "foreign_keys", true)
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../db/soteria-schema.sql"))
      .unwrap();
    connection
      .execute_batch(include_str!("../../../../db/data_test.sql"))
      .unwrap();
    connection
  }

  fn feed(json: &str) -> AppointmentFeed {
    serde_json::from_str(json).unwrap()
  }

  /// A feed with one appointment of web id 1.
  fn one(status: &str, email: &str, version: &str) -> AppointmentFeed {
    feed(&format!(
      r#"{{"appointments":[{{"appointmentNumber":"RDV-000042",
        "customer":{{"email":"{email}","name":"Ada","phoneNumber":"514-555-0199"}},
        "dateOccurring":"2026-12-16T15:10:23.643508Z","desktopVersionId":{version},"id":1,
        "status":"{status}","updatedAt":"2026-12-15T03:10:23.650140Z"}}],
        "now":"2026-12-15T03:10:23.654408Z"}}"#
    ))
  }

  /// Desktop row of web appointment 1.
  struct WebRow {
    id: i64,
    number: Option<i64>,
    date: String,
    time: String,
    approved: bool,
    service: Option<i64>,
    customer: i64,
    order: Option<i64>,
  }

  fn web_row(connection: &Connection) -> WebRow {
    connection
      .query_row(
        "SELECT id, appointment_number, date_occurring, time_occurring, approved, service_id,
           customer_id, service_order_id
         FROM appointment WHERE web_appointment_id = 1",
        (),
        |row| {
          Ok(WebRow {
            id: row.get(0)?,
            number: row.get(1)?,
            date: row.get(2)?,
            time: row.get(3)?,
            approved: row.get(4)?,
            service: row.get(5)?,
            customer: row.get(6)?,
            order: row.get(7)?,
          })
        },
      )
      .unwrap()
  }

  fn count(connection: &Connection, sql: &str) -> i64 {
    connection.query_row(sql, (), |row| row.get(0)).unwrap()
  }

  #[test]
  fn reads_numeric_part_of_web_number() {
    assert_eq!(appointment_number("RDV-000001"), Some(1));
    assert_eq!(appointment_number("RDV-123456"), Some(123_456));
    assert_eq!(appointment_number("RDV-"), None);
  }

  #[test]
  fn maps_feed_item_with_local_date_and_time() {
    let connection = seeded();
    let customers = count(&connection, "SELECT COUNT(*) FROM customer");

    apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();

    let WebRow {
      number,
      date,
      time,
      approved,
      service,
      customer,
      ..
    } = web_row(&connection);
    assert_eq!(number, Some(42));
    assert!(approved);
    assert_eq!(service, Some(6));
    // Local time of this computer, not UTC.
    let local: String = connection
      .query_row(
        "SELECT strftime('%Y-%m-%d %H:%M', '2026-12-16 15:10:23', 'localtime')",
        (),
        |row| row.get(0),
      )
      .unwrap();
    assert_eq!(format!("{date} {time}"), local);

    // New customer with name, email and phone.
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM customer"),
      customers + 1
    );
    let (name, email, phone): (String, String, Option<String>) = connection
      .query_row(
        "SELECT name, email, phone_number FROM customer WHERE id = ?1",
        (customer,),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
      )
      .unwrap();
    assert_eq!(
      (name.as_str(), email.as_str(), phone.as_deref()),
      ("Ada", "ada@example.com", Some("514-555-0199"))
    );

    // Cursor and time of sync saved, error cleared.
    let (cursor, last_sync): (String, Option<String>) = connection
      .query_row(
        "SELECT web_cursor, web_last_sync FROM shop_settings",
        (),
        |row| Ok((row.get(0)?, row.get(1)?)),
      )
      .unwrap();
    assert_eq!(cursor, "2026-12-15T03:10:23.654408Z");
    assert!(last_sync.is_some());
    assert_eq!(
      since(&connection).unwrap().as_deref(),
      Some("2026-12-15T03:09:23.654Z")
    );
  }

  #[test]
  fn matches_existing_customer_by_email_ignoring_case() {
    let connection = seeded();
    let customers = count(&connection, "SELECT COUNT(*) FROM customer");

    apply_feed(
      &connection,
      &one("approved", "Jean.Tremblay@Example.com", "6"),
    )
    .unwrap();

    assert_eq!(web_row(&connection).customer, 1);
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM customer"),
      customers
    );
  }

  #[test]
  fn keeps_appointment_with_unknown_or_no_service() {
    for version in ["999", "null"] {
      let connection = seeded();

      apply_feed(&connection, &one("approved", "ada@example.com", version)).unwrap();
      create_service_orders(&connection).unwrap();

      let row = web_row(&connection);
      assert!(row.approved, "{version}");
      assert_eq!((row.service, row.order), (None, None), "{version}");
    }
  }

  fn is_new(connection: &Connection) -> bool {
    count(
      connection,
      "SELECT is_new FROM appointment WHERE web_appointment_id = 1",
    ) == 1
  }

  #[test]
  fn only_insert_marks_appointment_new() {
    let connection = seeded();

    apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();
    assert!(is_new(&connection));

    // Repeated pull keeps flag as it is, set or cleared.
    apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();
    assert!(is_new(&connection));

    connection
      .execute(
        "UPDATE appointment SET is_new = 0 WHERE web_appointment_id = 1",
        (),
      )
      .unwrap();

    apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();
    apply_feed(&connection, &one("cancelled", "ada@example.com", "6")).unwrap();
    assert!(!is_new(&connection));
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM appointment WHERE is_new = 1"
      ),
      0
    );
  }

  #[test]
  fn cancel_or_reject_clears_new_flag() {
    for status in ["cancelled", "rejected"] {
      let connection = seeded();

      apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();
      apply_feed(&connection, &one(status, "ada@example.com", "6")).unwrap();
      assert!(!is_new(&connection), "{status}");
    }
  }

  #[test]
  fn cancel_updates_and_archives_waiting_order() {
    let connection = seeded();
    apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();
    create_service_orders(&connection).unwrap();
    let WebRow { id, order, .. } = web_row(&connection);
    let order = order.unwrap();

    apply_feed(&connection, &one("cancelled", "ada@example.com", "6")).unwrap();

    let after = web_row(&connection);
    assert_eq!(after.id, id, "same row is updated");
    assert!(!after.approved);
    assert_eq!(
      count(
        &connection,
        &format!("SELECT status_id FROM service_order WHERE id = {order}")
      ),
      STATUS_ARCHIVED
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM appointment WHERE web_appointment_id = 1"
      ),
      1
    );
  }

  #[test]
  fn reject_leaves_order_in_progress() {
    let connection = seeded();
    apply_feed(&connection, &one("approved", "ada@example.com", "6")).unwrap();
    create_service_orders(&connection).unwrap();
    let order = web_row(&connection).order.unwrap();
    connection
      .execute(
        "UPDATE service_order SET status_id = ?1 WHERE id = ?2",
        (STATUS_IN_PROGRESS, order),
      )
      .unwrap();

    apply_feed(&connection, &one("rejected", "ada@example.com", "6")).unwrap();

    assert!(!web_row(&connection).approved);
    assert_eq!(
      count(
        &connection,
        &format!("SELECT status_id FROM service_order WHERE id = {order}")
      ),
      STATUS_IN_PROGRESS
    );
  }

  #[test]
  fn not_set_up_writes_nothing() {
    let mut connection = seeded();
    let appointments = count(&connection, "SELECT COUNT(*) FROM appointment");

    let status = tauri::async_runtime::block_on(sync(&mut connection)).unwrap();

    assert_eq!(
      status,
      WebSyncStatus {
        set_up: false,
        last_sync: None,
        last_error: None,
      }
    );
    assert_eq!(
      count(&connection, "SELECT COUNT(*) FROM appointment"),
      appointments
    );
    assert_eq!(
      count(
        &connection,
        "SELECT COUNT(*) FROM shop_settings
         WHERE web_cursor IS NULL AND web_last_sync IS NULL AND web_last_error IS NULL"
      ),
      1
    );
  }

  #[test]
  fn failure_keeps_cursor_and_saves_error() {
    let mut connection = seeded();
    connection
      .execute(
        "UPDATE shop_settings SET web_address = ?1, web_key = 'key',
           web_cursor = '2026-12-15T03:10:23Z', web_last_sync = '2026-12-15 10:00'",
        (super::super::closed_port_address(),),
      )
      .unwrap();

    let status = tauri::async_runtime::block_on(sync(&mut connection)).unwrap();

    assert_eq!(
      status,
      WebSyncStatus {
        set_up: true,
        last_sync: Some(String::from("2026-12-15 10:00")),
        last_error: Some(String::from("The web portal can't be reached.")),
      }
    );
    let cursor: String = connection
      .query_row("SELECT web_cursor FROM shop_settings", (), |row| row.get(0))
      .unwrap();
    assert_eq!(cursor, "2026-12-15T03:10:23Z");
    assert_eq!(read_status(&connection).unwrap(), status);
  }

  #[test]
  fn no_since_before_first_sync() {
    assert_eq!(since(&seeded()).unwrap(), None);
  }
}
