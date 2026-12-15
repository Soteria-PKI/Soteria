//! Prices of service order lines (SS-266). A line freezes its unit price, unit
//! cost and discount when it is added, from current values of its item,
//! labour or assembly, or from its service version.

use super::complete_assembly::{effective_cost_sql, price_sql};
use rusqlite::{Connection, OptionalExtension, Result};
use serde::Serialize;
use ts_rs::TS;

/// Service order line tables of records, by record table.
pub(crate) const RECORD_KINDS: [&str; 3] = ["item", "labour", "assembly"];

/// SQL condition: row `discount` takes a percent off (else an amount).
const PERCENT_SQL: &str = "LOWER(COALESCE(discount.discount_type, '')) LIKE 'percent%'";

/// Frozen values of one service order line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinePrice {
  /// Price of 1 unit, frozen when line was added, or set by hand.
  pub(crate) unit_price: f64,
  /// Cost of 1 unit, frozen when line was added.
  pub(crate) unit_cost: f64,
  /// Dollars off each unit ("Fixed" discount), if any.
  pub(crate) discount_amount: Option<f64>,
  /// Percent off line ("Percentage" discount), if any.
  pub(crate) discount_percent: Option<f64>,
  /// Price was set by hand ("Changed").
  pub(crate) price_changed: bool,
  /// Values were copied from inventory at upgrade (estimated).
  pub(crate) price_estimated: bool,
}

/// Current values of record `id` in table `kind` (item, labour or assembly)
/// for a new line: price (effective price of an assembly), cost and discount.
/// An empty price or cost counts as 0; an unknown record gives all 0.
pub(crate) fn current_price(connection: &Connection, kind: &str, id: i64) -> Result<LinePrice> {
  let price = price_sql(kind, "target");
  let cost = if kind == "assembly" {
    effective_cost_sql("target")
  } else {
    "target.cost".to_string()
  };
  let found = connection
    .query_row(
      &format!(
        "SELECT COALESCE({price}, 0), COALESCE({cost}, 0),
           (SELECT discount.amount FROM discount
            WHERE discount.id = target.discount_id AND NOT {PERCENT_SQL}),
           (SELECT discount.amount FROM discount
            WHERE discount.id = target.discount_id AND {PERCENT_SQL})
         FROM {kind} AS target WHERE target.id = ?1"
      ),
      (id,),
      |row| {
        Ok(LinePrice {
          unit_price: row.get(0)?,
          unit_cost: row.get(1)?,
          discount_amount: row.get(2)?,
          discount_percent: row.get(3)?,
          price_changed: false,
          price_estimated: false,
        })
      },
    )
    .optional()?;
  Ok(found.unwrap_or_default())
}

/// Values of service version `id` for a new service line: its final price,
/// and current cost of its parts × their quantity (a version freezes no cost).
/// No discount. An unknown version gives all 0.
pub(crate) fn version_price(connection: &Connection, id: i64) -> Result<LinePrice> {
  let unit_price: Option<f64> = connection
    .query_row("SELECT price FROM service WHERE id = ?1", (id,), |row| {
      row.get(0)
    })
    .optional()?
    .flatten();
  let mut unit_cost = 0.0;
  for kind in RECORD_KINDS {
    let cost = if kind == "assembly" {
      effective_cost_sql("target")
    } else {
      "target.cost".to_string()
    };
    let sum: f64 = connection.query_row(
      &format!(
        "SELECT COALESCE(SUM(COALESCE({cost}, 0) * line.quantity), 0)
         FROM junc_service_{kind} AS line JOIN {kind} AS target ON target.id = line.{kind}_id
         WHERE line.service_id = ?1"
      ),
      (id,),
      |row| row.get(0),
    )?;
    unit_cost += sum;
  }
  Ok(LinePrice {
    unit_price: unit_price.unwrap_or(0.0),
    unit_cost,
    ..LinePrice::default()
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Real schema and test data.
  pub(crate) fn seeded() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    crate::backend::db::database_connection::prepare(&connection).unwrap();
    connection
      .execute_batch(include_str!("../../../../../db/data_test.sql"))
      .unwrap();
    connection
  }

  #[test]
  fn current_price_reads_price_cost_and_discount() {
    let connection = seeded();
    connection
      .execute_batch(
        "INSERT INTO item (id, name, price, cost, discount_id) VALUES
           (900, 'Percent item', 20.0, 8.0, 1), (901, 'Fixed item', 30.0, NULL, 3),
           (902, 'Plain item', NULL, 4.0, NULL);
         INSERT INTO assembly (id, name, price, cost) VALUES (900, 'Kit', NULL, NULL);
         INSERT INTO junc_assembly_item (assembly_id, item_id, quantity) VALUES
           (900, 900, 2), (900, 902, 1);",
      )
      .unwrap();

    let percent = current_price(&connection, "item", 900).unwrap();
    assert_eq!(
      (
        percent.unit_price,
        percent.unit_cost,
        percent.discount_percent
      ),
      (20.0, 8.0, Some(10.0))
    );
    assert_eq!(percent.discount_amount, None);

    let fixed = current_price(&connection, "item", 901).unwrap();
    assert_eq!((fixed.unit_cost, fixed.discount_amount), (0.0, Some(25.0)));
    assert_eq!(fixed.discount_percent, None);

    let plain = current_price(&connection, "item", 902).unwrap();
    assert_eq!((plain.unit_price, plain.unit_cost), (0.0, 4.0));
    assert_eq!(
      (plain.discount_amount, plain.discount_percent),
      (None, None)
    );

    // Kit without price and cost: calculated from its items.
    let kit = current_price(&connection, "assembly", 900).unwrap();
    assert_eq!((kit.unit_price, kit.unit_cost), (40.0, 20.0));

    // Unknown record: all 0.
    assert_eq!(
      current_price(&connection, "labour", 9999).unwrap(),
      LinePrice::default()
    );
  }
}
