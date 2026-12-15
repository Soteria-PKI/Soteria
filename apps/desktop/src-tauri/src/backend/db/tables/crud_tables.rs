use crate::define_table_crud;

define_table_crud! {
  pub struct Appointment {
    appointment_number: Option<i64>,
    date_taken: String,
    date_occurring: String,
    approved: bool,
    service_id: Option<i64>,
    customer_id: Option<i64>,
    /// HH:MM, 24 h.
    time_occurring: String,
    /// Id of linked service order (made from this appointment), if any.
    pub(crate) service_order_id: Option<i64>,
    /// Id of appointment on web portal; `None` for one made on desktop.
    web_appointment_id: Option<i64>,
    /// Inserted by a web sync and not opened yet (SS-279); opening its
    /// popover or its service order clears it.
    pub(crate) is_new: bool,
  }

  pub struct Category {
    name: String,
    description: Option<String>,
  }

  pub struct Customer {
    date_created: String,
    name: String,
    email: Option<String>,
    phone_number: Option<String>,
  }

  pub struct Discount {
    discount_type: Option<String>,
    amount: Option<i64>,
  }

  pub struct Employee {
    employee_number: String,
    name: String,
    date_created: String,
    email: Option<String>,
    phone_number: Option<String>,
    title: Option<String>,
  }

  /// A valid purchase order status (for example "Pending").
  pub struct PoStatus {
    name: String,
  }

  pub struct Sale {
    timestamp: String,
    customer_id: i64,
    employee_id: i64,
    discount_id: Option<i64>,
    item_box_id: Option<i64>,
    item_id: Option<i64>,
    assembly_id: Option<i64>,
    labour_id: Option<i64>,
    service_order_id: Option<i64>,
  }

  /// A working copy of a service, or a frozen version of one (`status_id` 4).
  /// Lines are in `junc_service_labour`, `junc_service_item` and
  /// `junc_service_assembly`.
  pub struct Service {
    pub(crate) name: String,
    pub(crate) description: Option<String>,
    pub(crate) category_id: Option<i64>,
    pub(crate) employee_id: Option<i64>,
    pub(crate) status_id: i64,
    /// Manual price of a working copy, or final price of a version.
    pub(crate) price: Option<f64>,
    pub(crate) notes_internal: Option<String>,
    pub(crate) version_of: Option<i64>,
    pub(crate) version_number: Option<i64>,
    /// Date of publish (YYYY-MM-DD), on a version only.
    pub(crate) published_on: Option<String>,
  }

  /// A service state: draft, published, archived, or version.
  pub struct ServiceStatus {
    name: String,
  }

  pub struct ServiceOrder {
    date_created: String,
    date_due: Option<String>,
    employee_id: Option<i64>,
    customer_id: Option<i64>,
    notes_receipt: Option<String>,
    notes_internal: Option<String>,
    /// See `so_status`: 1 En attente, 2 En cours, 3 Fini, 4 Archivé.
    pub(crate) status_id: i64,
  }

  /// A valid service order status (for example "En cours").
  pub struct SoStatus {
    name: String,
  }

  pub struct TaxClass {
    class: String,
    amount: i64,
  }
}

pub use no_delete::{Assembly, Item, ItemBox, Labour, Vendor};

/// Tables that frontend can create, read and update but not delete: `lib.rs`
/// registers no `delete_` command for them (SS-259, SS-258, SS-262). Other rows
/// link to them (order and service lines, vendor links, box contents, assembly
/// lines, tags), so a plain delete fails with a foreign key error, or leaves
/// lines behind on a connection without foreign keys. `archive.rs` archives,
/// restores, and deletes unused ones (SS-264).
pub mod no_delete {
  // The macro also makes a delete command. No code uses it.
  #![allow(dead_code)]

  use crate::define_table_crud;

  define_table_crud! {
    /// `price` empty = calculated from items; a value = manual price. `cost` is
    /// written at each save (`complete_assembly.rs`). Kit stock: empty = 0.
    pub struct Assembly {
      pub(crate) sku: Option<String>,
      pub(crate) name: String,
      pub(crate) cost: Option<f64>,
      pub(crate) price: Option<f64>,
      pub(crate) discount_id: Option<i64>,
      pub(crate) tax_class_id: Option<i64>,
      pub(crate) quantity: Option<i64>,
      /// Low-stock threshold; empty = none.
      pub(crate) low_stock_at: Option<i64>,
      /// Archived (SS-264, `archive.rs`). Reads always give it. Create always
      /// makes an active record; generic `update` keeps stored value, and
      /// `update_` command refuses an archived record.
      #[serde(default)]
      #[ts(as = "Option<bool>", optional)]
      pub(crate) archived: bool,
    }

    pub struct Item {
      pub(crate) sku: Option<String>,
      pub(crate) name: String,
      pub(crate) cost: Option<f64>,
      pub(crate) price: Option<f64>,
      pub(crate) quantity: Option<i64>,
      pub(crate) discount_id: Option<i64>,
      pub(crate) tax_class_id: Option<i64>,
      /// Low-stock threshold; empty = none.
      pub(crate) low_stock_at: Option<i64>,
      /// Archived (SS-264, `archive.rs`). Reads always give it. Create always
      /// makes an active record; generic `update` keeps stored value, and
      /// `update_` command refuses an archived record.
      #[serde(default)]
      #[ts(as = "Option<bool>", optional)]
      pub(crate) archived: bool,
    }

    pub struct ItemBox {
      pub(crate) sku: Option<String>,
      pub(crate) name: String,
      pub(crate) cost: Option<f64>,
      pub(crate) price: Option<f64>,
      pub(crate) quantity: Option<i64>,
      pub(crate) contained_item_id: Option<i64>,
      pub(crate) contained_quantity: Option<i64>,
      pub(crate) discount_id: Option<i64>,
      pub(crate) tax_class_id: Option<i64>,
      /// Low-stock threshold; empty = none.
      pub(crate) low_stock_at: Option<i64>,
      /// Archived (SS-264, `archive.rs`). Reads always give it. Create always
      /// makes an active record; generic `update` keeps stored value, and
      /// `update_` command refuses an archived record.
      #[serde(default)]
      #[ts(as = "Option<bool>", optional)]
      pub(crate) archived: bool,
    }

    pub struct Labour {
      pub(crate) sku: Option<String>,
      pub(crate) name: String,
      pub(crate) cost: Option<f64>,
      pub(crate) price: Option<f64>,
      pub(crate) duration: Option<i64>,
      pub(crate) discount_id: Option<i64>,
      pub(crate) tax_class_id: Option<i64>,
      /// Archived (SS-264, `archive.rs`). Reads always give it. Create always
      /// makes an active record; generic `update` keeps stored value, and
      /// `update_` command refuses an archived record.
      #[serde(default)]
      #[ts(as = "Option<bool>", optional)]
      pub(crate) archived: bool,
    }

    pub struct Vendor {
      name: String
    }
  }
}

/// Tables that the frontend can only read: `lib.rs` registers only their
/// `read_` and `read_one_` commands, or none for tags (`read_tags` reads them).
/// Writes skip rules of other commands: stock and the "Fini" lock of service
/// orders (`complete_service_order.rs`), frozen lines of published service
/// versions (`complete_service.rs`), status rules and stock of purchase orders
/// (`complete_purchase_order.rs`), vendor links (`vendor_links.rs`), tag names
/// and unused tags (`tags.rs`), and the schema version. Backend code can use
/// the helpers (`insert`, `update`).
pub mod read_only {
  // The macro also makes create, update and delete commands. No code uses them.
  #![allow(dead_code)]

  use crate::define_table_crud;

  define_table_crud! {
    /// Schema version of the database. One row only (`CHECK (id = 1)`).
    pub struct DatabaseVersion {
      version: i64,
    }

    pub struct JuncAssemblyItem {
      assembly_id: Option<i64>,
      item_id: Option<i64>,
      quantity: Option<i64>,
    }

    /// Price of a line in a frozen version; `None` in a working copy.
    pub struct JuncServiceLabour {
      service_id: i64,
      labour_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
    }

    /// Price of a line in a frozen version; `None` in a working copy.
    pub struct JuncServiceItem {
      service_id: i64,
      item_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
    }

    /// Price of a line in a frozen version; `None` in a working copy.
    pub struct JuncServiceAssembly {
      service_id: i64,
      assembly_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
    }

    /// Frozen values: see `service_order_prices` (SS-266).
    pub struct JuncServiceOrderItem {
      service_order_id: i64,
      item_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
      unit_cost: Option<f64>,
      discount_amount: Option<f64>,
      discount_percent: Option<f64>,
      price_changed: bool,
      price_estimated: bool,
    }

    /// Frozen values: see `service_order_prices` (SS-266).
    pub struct JuncServiceOrderLabour {
      service_order_id: i64,
      labour_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
      unit_cost: Option<f64>,
      discount_amount: Option<f64>,
      discount_percent: Option<f64>,
      price_changed: bool,
      price_estimated: bool,
    }

    /// Frozen values: see `service_order_prices` (SS-266).
    pub struct JuncServiceOrderAssembly {
      service_order_id: i64,
      assembly_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
      unit_cost: Option<f64>,
      discount_amount: Option<f64>,
      discount_percent: Option<f64>,
      price_changed: bool,
      price_estimated: bool,
    }

    /// Service line (SS-266): `service_id` is a frozen service version.
    pub struct JuncServiceOrderService {
      service_order_id: i64,
      service_id: i64,
      quantity: i64,
      unit_price: Option<f64>,
      unit_cost: Option<f64>,
      discount_amount: Option<f64>,
      discount_percent: Option<f64>,
      price_changed: bool,
      price_estimated: bool,
    }

    /// Purchase order. `status_id` 3 (Finished) is set only by
    /// `receive_purchase_order` (SS-259).
    pub struct PurchaseOrder {
      order_id: String,
      name: String,
      vendor_id: Option<i64>,
      order_date: String,
      arrival_date: Option<String>,
      pub(crate) status_id: i64,
    }

    pub struct JuncPurchaseOrderItem {
      purchase_order_id: i64,
      item_id: i64,
      quantity: i64,
      cost: Option<f64>,
      /// Counted at receipt; empty before receipt and on orders finished before SS-259.
      received_quantity: Option<i64>,
    }

    pub struct JuncPurchaseOrderItemBox {
      purchase_order_id: i64,
      item_box_id: i64,
      quantity: i64,
      cost: Option<f64>,
      /// Counted at receipt; empty before receipt and on orders finished before SS-259.
      received_quantity: Option<i64>,
    }

    /// Vendor link of an item (SS-259). Only `set_vendor_links` writes it.
    pub struct JuncItemVendor {
      pub(crate) item_id: i64,
      pub(crate) vendor_id: i64,
      /// Cost of one unit from this vendor. Empty only on a link that migration
      /// made from an item without cost.
      pub(crate) cost: Option<f64>,
      pub(crate) vendor_sku: Option<String>,
      pub(crate) preferred: bool,
    }

    /// Vendor link of a box (SS-259). Only `set_vendor_links` writes it.
    pub struct JuncItemBoxVendor {
      pub(crate) item_box_id: i64,
      pub(crate) vendor_id: i64,
      /// Cost of one box from this vendor. Empty only on a link that migration
      /// made from a box without cost.
      pub(crate) cost: Option<f64>,
      pub(crate) vendor_sku: Option<String>,
      pub(crate) preferred: bool,
    }

    /// Tag of items, boxes, labour and assemblies (SS-262). Only `set_tags`
    /// writes tags and their links (`tags.rs`).
    pub struct Tag {
      name: Option<String>
    }

    // Link tables (SS-253). A link with 2 ids is unique: a second row with the
    // same 2 ids is refused. Tag links can have a NULL id, and the UNIQUE rule
    // does not check a row with NULL, so those rows can repeat.

    pub struct JuncAssemblyTag {
      tag_id: Option<i64>,
      assembly_id: Option<i64>,
    }

    pub struct JuncLabourTag {
      tag_id: Option<i64>,
      labour_id: Option<i64>,
    }

    pub struct JuncItemBoxTag {
      tag_id: Option<i64>,
      item_box_id: Option<i64>,
    }

    pub struct JuncItemTag {
      tag_id: Option<i64>,
      item_id: Option<i64>,
    }
  }

  #[cfg(test)]
  mod tests {
    use super::*;

    /// Macro helpers on a link table and on database_version.
    #[test]
    fn link_and_version_rows_use_macro_helpers() {
      let conn = Connection::open_in_memory().unwrap();
      conn
        .execute_batch(include_str!("../../../../../db/soteria-schema.sql"))
        .unwrap();
      conn
        .execute_batch(
          "INSERT INTO service_order (id, date_created) VALUES (1, '2026-01-01');
           INSERT INTO labour (id, name) VALUES (1, 'Labour');",
        )
        .unwrap();

      let mut line = JuncServiceOrderLabour {
        service_order_id: 1,
        labour_id: 1,
        quantity: 2,
        ..Default::default()
      };
      line.id = line.insert(&conn).unwrap();
      line.quantity = 5;
      assert_eq!(line.update(&conn).unwrap(), 1);
      let read = conn
        .query_row(
          &format!(
            "SELECT * FROM {} WHERE id = ?1",
            JuncServiceOrderLabour::TABLE
          ),
          (line.id,),
          JuncServiceOrderLabour::from_row,
        )
        .unwrap();
      assert_eq!(
        (read.service_order_id, read.labour_id, read.quantity),
        (1, 1, 5)
      );
      // Same link again is refused.
      assert!(
        JuncServiceOrderLabour {
          service_order_id: 1,
          labour_id: 1,
          quantity: 1,
          ..Default::default()
        }
        .insert(&conn)
        .is_err()
      );

      let mut version = conn
        .query_row(
          "SELECT * FROM database_version",
          (),
          DatabaseVersion::from_row,
        )
        .unwrap();
      assert_eq!((version.id, version.version), (1, 1));
      version.version = 2;
      assert_eq!(version.update(&conn).unwrap(), 1);
      // CHECK (id = 1): no second row.
      assert!(
        DatabaseVersion {
          version: 3,
          ..Default::default()
        }
        .insert(&conn)
        .is_err()
      );
    }
  }
}
