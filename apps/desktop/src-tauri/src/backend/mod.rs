/// Account creation and login.
pub mod account;

/// Text files saved with a "Save as" dialog (SS-259).
pub mod save_file;

/// Print dialog for "Save as PDF" (SS-259).
pub mod print;

/// Database modules.
pub mod db {
  /// Database connection handling.
  pub mod database_connection;

  /// Migration of old purchase order columns.
  pub mod po_migration;

  /// Migration of old service columns, and frozen service versions.
  pub mod service_migration;

  /// Migration of appointment time, service order link, and labour quantity.
  pub mod appointment_migration;

  /// Migration of junction tables and database_version to an id column.
  pub mod junction_migration;

  /// Migration of stock and low-stock threshold columns of the inventory.
  pub mod inventory_migration;

  /// Vendor links from old `vendor_id` columns of items and boxes (SS-259).
  pub mod vendor_migration;

  /// Frozen prices of service order lines (SS-266).
  pub mod so_price_migration;

  /// Web appointment id, sent service version and web settings (plan 011).
  pub mod web_sync_migration;

  /// Table modules.
  pub mod tables {
    /// Table definitions.
    pub mod crud_tables;

    /// CRUD definition macro.
    pub mod define_table_crud;

    /// Purchase orders with their item and item box lines.
    pub mod complete_purchase_order;

    /// Service orders with their item, labour and assembly lines.
    pub mod complete_service_order;

    /// Services with their lines, versions, and calculated prices.
    pub mod complete_service;

    /// Assemblies with their item lines, calculated and effective prices.
    pub mod complete_assembly;

    /// Approved appointments and their automatic service orders.
    pub mod complete_appointment;

    /// Rules shared by items, boxes, labour and assemblies: usage, type
    /// change, and SKU check.
    pub mod inventory;

    /// Vendor links of items and boxes, written as a full list (SS-259).
    pub mod vendor_links;

    /// Items and boxes to order: below zero or low on stock (SS-260).
    pub mod reorder_list;

    /// Tags of items, boxes, labour and assemblies (SS-262).
    pub mod tags;

    /// Frozen prices of service order lines (SS-266).
    pub mod service_order_prices;

    /// Shop name and address for printed quotes (SS-266), and web portal
    /// address and key (plan 011).
    pub mod shop_settings;

    /// Archive, restore and delete of items, boxes, labour and assemblies, and
    /// reads without archived records for pickers (SS-264).
    pub mod archive;
  }
}

/// HTTP client of web portal (plan 011): address and key from shop settings.
pub mod web_portal;

/// Utility modules.
pub mod util {
  /// Tauri handler generator helper macro.
  pub mod tauri_handler;
}
