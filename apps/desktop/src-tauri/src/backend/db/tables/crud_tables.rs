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
  }

  pub struct Assembly {
    sku: Option<String>,
    name: String,
    cost: Option<f64>,
    price: Option<f64>,
    discount_id: Option<i64>,
    tax_class_id: Option<i64>,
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

  pub struct Item {
    sku: Option<String>,
    name: String,
    cost: Option<f64>,
    price: Option<f64>,
    quantity: Option<i64>,
    discount_id: Option<i64>,
    tax_class_id: Option<i64>,
    vendor_id: Option<i64>,
  }

  pub struct ItemBox {
    sku: Option<String>,
    name: String,
    cost: Option<f64>,
    price: Option<f64>,
    quantity: Option<i64>,
    contained_item_id: Option<i64>,
    contained_quantity: Option<i64>,
    discount_id: Option<i64>,
    tax_class_id: Option<i64>,
    vendor_id: Option<i64>,
  }

  pub struct Labour {
    sku: Option<String>,
    name: String,
    cost: Option<f64>,
    price: Option<f64>,
    duration: Option<i64>,
    discount_id: Option<i64>,
    tax_class_id: Option<i64>,
  }

  /// A valid purchase order status (for example "Pending").
  pub struct PoStatus {
    name: String,
  }

  pub struct PurchaseOrder {
    order_id: String,
    name: String,
    vendor_id: Option<i64>,
    order_date: String,
    arrival_date: Option<String>,
    pub(crate) status_id: i64,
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

  pub struct Tag {
    name: Option<String>
  }

  pub struct TaxClass {
    class: String,
    amount: i64,
  }

  pub struct Vendor {
    name: String
  }
}
