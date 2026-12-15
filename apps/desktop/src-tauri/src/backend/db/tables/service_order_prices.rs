//! Prices of service order lines (SS-266). A line freezes its unit price, unit
//! cost and discount when it is added, from current values of its item,
//! labour or assembly, or from its service version.

use super::complete_assembly::{effective_cost_sql, price_sql};
use super::complete_service::open;
use super::complete_service_order::{
  CompleteServiceOrderInput, ResolvedLine, resolve_lines, stored_lines,
};
use rusqlite::{Connection, OptionalExtension, Result};
use serde::Serialize;
use std::collections::BTreeMap;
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

/// SQL expression of unit cost of row `alias` in table `kind` (item, labour or
/// assembly): effective cost of an assembly, else its `cost` column.
pub(crate) fn cost_sql(kind: &str, alias: &str) -> String {
  if kind == "assembly" {
    effective_cost_sql(alias)
  } else {
    format!("{alias}.cost")
  }
}

/// Current values of record `id` in table `kind` (item, labour or assembly)
/// for a new line: price (effective price of an assembly), cost and discount.
/// An empty price or cost counts as 0; an unknown record gives all 0.
pub(crate) fn current_price(connection: &Connection, kind: &str, id: i64) -> Result<LinePrice> {
  let price = price_sql(kind, "target");
  let cost = cost_sql(kind, "target");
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
    let cost = cost_sql(kind, "target");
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

/// Tax of an order for one tax class.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaxTotal {
  pub(crate) tax_class_id: i64,
  /// Name of tax class (for example "Standard").
  pub(crate) name: String,
  /// Rate in percent.
  pub(crate) rate: f64,
  /// Rate × discounted line totals of this class, rounded to cents.
  pub(crate) amount: f64,
}

/// Line table of a service order line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LineTable {
  Item,
  Labour,
  Assembly,
  Service,
}

impl LineTable {
  fn of(table: &str) -> LineTable {
    match table {
      "item" => LineTable::Item,
      "labour" => LineTable::Labour,
      "assembly" => LineTable::Assembly,
      _ => LineTable::Service,
    }
  }
}

/// Values of one line of an order draft, as a save would write them.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DraftLinePrice {
  pub(crate) table: LineTable,
  /// Id of item, labour, assembly or service version.
  pub(crate) target_id: i64,
  pub(crate) price: LinePrice,
}

/// Totals of a service order (SS-266), in dollars rounded to cents.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrderTotals {
  /// Sum of unit price × quantity.
  pub(crate) subtotal: f64,
  /// Sum of line discounts.
  pub(crate) discounts: f64,
  /// One tax per tax class of lines, by tax class id.
  pub(crate) taxes: Vec<TaxTotal>,
  /// Subtotal − discounts + taxes.
  pub(crate) total: f64,
  /// Sum of unit cost × quantity.
  pub(crate) total_cost: f64,
  /// (Subtotal − discounts) − total cost.
  pub(crate) margin: f64,
  /// Margin / (subtotal − discounts) × 100; none when that base is 0.
  pub(crate) margin_percent: Option<f64>,
  /// Each line with frozen values (saved line) or current values (new
  /// line), and a price set by hand.
  pub(crate) lines: Vec<DraftLinePrice>,
}

/// Totals of an order draft (saved or not): saved lines keep their frozen
/// values, new lines get current ones, and prices set by hand count.
#[tauri::command]
pub(crate) fn read_service_order_totals(
  order: CompleteServiceOrderInput,
) -> Result<OrderTotals, String> {
  let connection = open()?;
  draft_totals(&connection, &order).map_err(|error| error.to_string())
}

fn draft_totals(connection: &Connection, draft: &CompleteServiceOrderInput) -> Result<OrderTotals> {
  let stored = stored_lines(connection, draft.service_order.id)?;
  order_totals(connection, &resolve_lines(connection, draft, &stored)?)
}

/// Rounds dollars to cents.
pub(crate) fn cents(amount: f64) -> f64 {
  (amount * 100.0).round() / 100.0
}

/// Totals of `lines`. Taxes are computed on discounted line totals and
/// rounded once per tax class.
pub(crate) fn order_totals(connection: &Connection, lines: &[ResolvedLine]) -> Result<OrderTotals> {
  let mut subtotal = 0.0;
  let mut discounts = 0.0;
  let mut cost = 0.0;
  let mut taxed: BTreeMap<i64, f64> = BTreeMap::new();
  for line in lines {
    let quantity = line.quantity as f64;
    let line_total = line.price.unit_price * quantity;
    // A discount never takes a line below 0.
    let discount = match (line.price.discount_amount, line.price.discount_percent) {
      (Some(amount), _) => amount * quantity,
      (None, Some(percent)) => line_total * percent / 100.0,
      (None, None) => 0.0,
    }
    .min(line_total);
    subtotal += line_total;
    discounts += discount;
    cost += line.price.unit_cost * quantity;
    for (class, share) in tax_shares(connection, line, line_total - discount)? {
      *taxed.entry(class).or_insert(0.0) += share;
    }
  }

  let mut taxes = Vec::new();
  for (tax_class_id, base) in taxed {
    let (name, rate): (String, f64) = connection.query_row(
      "SELECT class, amount FROM tax_class WHERE id = ?1",
      (tax_class_id,),
      |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    taxes.push(TaxTotal {
      tax_class_id,
      name,
      rate,
      amount: cents(base * rate / 100.0),
    });
  }

  let subtotal = cents(subtotal);
  let discounts = cents(discounts);
  let total_cost = cents(cost);
  let net = cents(subtotal - discounts);
  let margin = cents(net - total_cost);
  Ok(OrderTotals {
    subtotal,
    discounts,
    total: cents(net + taxes.iter().map(|tax| tax.amount).sum::<f64>()),
    taxes,
    total_cost,
    margin,
    margin_percent: (net != 0.0).then(|| margin / net * 100.0),
    lines: lines
      .iter()
      .map(|line| DraftLinePrice {
        table: LineTable::of(line.table),
        target_id: line.target,
        price: line.price,
      })
      .collect(),
  })
}

/// Taxed amounts of `line` by tax class, from its discounted total `net`.
/// A service line splits `net` over its parts by part price × quantity (or
/// evenly when all are 0), and taxes each share with class of its part.
fn tax_shares(connection: &Connection, line: &ResolvedLine, net: f64) -> Result<Vec<(i64, f64)>> {
  if line.table != "service" {
    let class: Option<i64> = connection
      .query_row(
        &format!("SELECT tax_class_id FROM {} WHERE id = ?1", line.table),
        (line.target,),
        |row| row.get(0),
      )
      .optional()?
      .flatten();
    return Ok(class.map(|class| (class, net)).into_iter().collect());
  }

  let mut parts: Vec<(Option<i64>, f64)> = Vec::new();
  for kind in RECORD_KINDS {
    let mut statement = connection.prepare(&format!(
      "SELECT target.tax_class_id, COALESCE(line.unit_price, 0) * line.quantity
       FROM junc_service_{kind} AS line JOIN {kind} AS target ON target.id = line.{kind}_id
       WHERE line.service_id = ?1"
    ))?;
    let rows = statement.query_map((line.target,), |row| Ok((row.get(0)?, row.get(1)?)))?;
    for row in rows {
      parts.push(row?);
    }
  }
  let weight: f64 = parts.iter().map(|(_, value)| value).sum();
  let count = parts.len() as f64;
  Ok(
    parts
      .into_iter()
      .filter_map(|(class, value)| {
        let share = if weight > 0.0 {
          net * value / weight
        } else {
          net / count
        };
        class.map(|class| (class, share))
      })
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Tax classes 900 "GST" 5 %, 901 "QST" 9.975 %, 902 "Zero" 0 %; items
  /// 900 (GST), 901 (QST), 902 (no class), 903 (Zero); labour 900 (QST);
  /// service versions 900 (parts priced), 901 (parts at 0), 902 (no parts).
  fn taxed() -> Connection {
    let connection = seeded();
    connection
      .execute_batch(
        "INSERT INTO tax_class (id, class, amount) VALUES
           (900, 'GST', 5), (901, 'QST', 9.975), (902, 'Zero', 0);
         INSERT INTO item (id, name, price, tax_class_id) VALUES
           (900, 'GST item', 10.0, 900), (901, 'QST item', 1.0, 901),
           (902, 'Untaxed item', 1.0, NULL), (903, 'Zero item', 1.0, 902);
         INSERT INTO labour (id, name, price, tax_class_id) VALUES (900, 'QST labour', 30.0, 901);
         INSERT INTO service (id, name, status_id) VALUES
           (910, 'Priced', 2), (911, 'Unpriced', 2), (912, 'Empty', 2);
         INSERT INTO service (id, name, status_id, price, version_of, version_number) VALUES
           (900, 'Priced', 4, 200.0, 910, 1), (901, 'Unpriced', 4, 50.0, 911, 1),
           (902, 'Empty', 4, 10.0, 912, 1);
         INSERT INTO junc_service_item (service_id, item_id, quantity, unit_price) VALUES
           (900, 900, 2, 10.0), (900, 902, 1, 20.0), (901, 900, 1, NULL);
         INSERT INTO junc_service_labour (service_id, labour_id, quantity, unit_price) VALUES
           (900, 900, 1, 60.0), (901, 900, 3, 0.0);",
      )
      .unwrap();
    connection
  }

  fn line(table: &'static str, target: i64, quantity: i64, price: LinePrice) -> ResolvedLine {
    ResolvedLine {
      table,
      target,
      quantity,
      price,
    }
  }

  fn priced(unit_price: f64) -> LinePrice {
    LinePrice {
      unit_price,
      ..LinePrice::default()
    }
  }

  fn tax(totals: &OrderTotals) -> Vec<(i64, f64)> {
    totals
      .taxes
      .iter()
      .map(|tax| (tax.tax_class_id, tax.amount))
      .collect()
  }

  #[test]
  fn totals_apply_discounts_taxes_and_margin() {
    let connection = taxed();
    let lines = [
      // 20 − 2 × $1 off = 18, GST.
      line(
        "item",
        900,
        2,
        LinePrice {
          unit_cost: 4.0,
          discount_amount: Some(1.0),
          ..priced(10.0)
        },
      ),
      // 90 − 10 % = 81, QST.
      line(
        "labour",
        900,
        3,
        LinePrice {
          unit_cost: 12.0,
          discount_percent: Some(10.0),
          ..priced(30.0)
        },
      ),
      line("item", 902, 1, priced(5.0)),
      line("item", 903, 1, priced(7.0)),
    ];
    let totals = order_totals(&connection, &lines).unwrap();

    assert_eq!((totals.subtotal, totals.discounts), (122.0, 11.0));
    // 18 × 5 % = 0.90; 81 × 9.975 % = 8.07975; untaxed item has no entry.
    assert_eq!(tax(&totals), [(900, 0.9), (901, 8.08), (902, 0.0)]);
    assert_eq!(
      (totals.taxes[1].name.as_str(), totals.taxes[1].rate),
      ("QST", 9.975)
    );
    assert_eq!(totals.total, 119.98);
    assert_eq!((totals.total_cost, totals.margin), (44.0, 67.0));
    assert_eq!(totals.margin_percent, Some(67.0 / 111.0 * 100.0));
  }

  #[test]
  fn discount_is_capped_at_line_total() {
    let connection = taxed();
    let lines = [
      // $25 off a $10 item: 20 off, line at 0, no tax.
      line(
        "item",
        900,
        2,
        LinePrice {
          discount_amount: Some(25.0),
          ..priced(10.0)
        },
      ),
      // 150 % off: 30 off.
      line(
        "labour",
        900,
        1,
        LinePrice {
          discount_percent: Some(150.0),
          ..priced(30.0)
        },
      ),
      line("item", 901, 1, priced(5.0)),
    ];
    let totals = order_totals(&connection, &lines).unwrap();
    assert_eq!((totals.subtotal, totals.discounts), (55.0, 50.0));
    // 5 × 9.975 % = 0.49875; GST line at 0 gives 0, never below.
    assert_eq!(tax(&totals), [(900, 0.0), (901, 0.5)]);
    assert_eq!(totals.total, 5.5);
    assert_eq!(totals.margin_percent, Some(100.0));
  }

  #[test]
  fn totals_round_each_tax_on_order_total() {
    let connection = taxed();
    // 3 × 0.10 × 5 % = 0.015 → 0.02 (per line: 3 × 0.01 = 0.03).
    let lines = [
      line("item", 900, 1, priced(0.1)),
      line("item", 900, 1, priced(0.1)),
      line("item", 900, 1, priced(0.1)),
    ];
    let totals = order_totals(&connection, &lines).unwrap();
    assert_eq!(tax(&totals), [(900, 0.02)]);
    assert_eq!(totals.total, 0.32);
  }

  #[test]
  fn service_line_splits_tax_over_its_parts() {
    let connection = taxed();
    // Parts 20 GST, 20 untaxed, 60 QST: 200 → 40 GST, 40 none, 120 QST.
    let totals = order_totals(&connection, &[line("service", 900, 1, priced(200.0))]).unwrap();
    assert_eq!(tax(&totals), [(900, 2.0), (901, 11.97)]);
    assert_eq!(totals.total, 213.97);

    // Parts at 0 or empty: 100 split evenly, 50 GST and 50 QST.
    let totals = order_totals(&connection, &[line("service", 901, 2, priced(50.0))]).unwrap();
    assert_eq!(tax(&totals), [(900, 2.5), (901, 4.99)]);

    // No parts: no tax.
    let totals = order_totals(&connection, &[line("service", 902, 1, priced(10.0))]).unwrap();
    assert_eq!((tax(&totals), totals.total), (vec![], 10.0));
  }

  #[test]
  fn empty_order_has_no_margin_percent() {
    let connection = taxed();
    let totals = order_totals(&connection, &[]).unwrap();
    assert_eq!((totals.total, totals.margin), (0.0, 0.0));
    assert_eq!(totals.margin_percent, None);
  }

  #[test]
  fn draft_totals_use_current_and_hand_prices() {
    let connection = taxed();
    let draft: CompleteServiceOrderInput = serde_json::from_value(serde_json::json!({
      "serviceOrder": { "id": 0, "dateCreated": "2026-12-14", "statusId": 1 },
      "items": [{ "id": 900, "quantity": 2 }, { "id": 901, "quantity": 1, "unitPrice": 40.0 }],
      "labours": [],
      "assemblies": [],
      "services": [{ "id": 900, "quantity": 1 }],
    }))
    .unwrap();
    let totals = draft_totals(&connection, &draft).unwrap();
    // 2 × 10 + 40 (by hand) + 200 (version price).
    assert_eq!(totals.subtotal, 260.0);
    // GST (20 + 40) × 5 % = 3; QST (40 + 120) × 9.975 % = 15.96.
    assert_eq!(tax(&totals), [(900, 3.0), (901, 15.96)]);
  }

  #[test]
  fn draft_totals_give_line_prices() {
    let connection = taxed();
    connection
      .execute_batch(
        "UPDATE item SET cost = 4.0, discount_id = 1 WHERE id = 900;
         INSERT INTO service_order (id, date_created, status_id) VALUES (900, '2026-12-14', 1);
         INSERT INTO junc_service_order_labour
           (service_order_id, labour_id, quantity, unit_price, unit_cost) VALUES (900, 900, 1, 25.0, 11.0);",
      )
      .unwrap();
    let draft: CompleteServiceOrderInput = serde_json::from_value(serde_json::json!({
      "serviceOrder": { "id": 900, "dateCreated": "2026-12-14", "statusId": 1 },
      "items": [{ "id": 900, "quantity": 2 }, { "id": 901, "quantity": 1, "unitPrice": 40.0 }],
      "labours": [{ "id": 900, "quantity": 1 }],
      "assemblies": [],
      "services": [{ "id": 900, "quantity": 1 }],
    }))
    .unwrap();
    let lines = draft_totals(&connection, &draft).unwrap().lines;
    assert_eq!(lines.len(), 4);
    let price = |table: LineTable, id: i64| {
      lines
        .iter()
        .find(|line| line.table == table && line.target_id == id)
        .unwrap()
        .price
    };

    // New item: current price, cost and discount.
    let item = price(LineTable::Item, 900);
    assert_eq!((item.unit_price, item.unit_cost), (10.0, 4.0));
    assert_eq!(item.discount_percent, Some(10.0));
    // New item with a hand price.
    let hand = price(LineTable::Item, 901);
    assert_eq!((hand.unit_price, hand.price_changed), (40.0, true));
    // Saved labour keeps its frozen values, not current price 30.
    let labour = price(LineTable::Labour, 900);
    assert_eq!((labour.unit_price, labour.unit_cost), (25.0, 11.0));
    // New service line: price of its version.
    assert_eq!(price(LineTable::Service, 900).unit_price, 200.0);
  }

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
