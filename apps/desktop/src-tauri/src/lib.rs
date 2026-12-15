pub mod backend;
pub use backend::db::{
  database_connection::connect_database,
  tables::{
    archive, complete_appointment, complete_assembly, complete_purchase_order, complete_service,
    complete_service_order, crud_tables, inventory, reorder_list, service_order_prices,
    shop_settings, tags, vendor_links,
  },
};
use backend::web_portal::web_portal_commands;
use std::fs;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_dialog::init())
    .setup(|app| {
      let mut database_path = app.path().app_data_dir()?;
      println!("{:?}", database_path);
      fs::create_dir_all(&database_path)?;

      database_path.push("soteria-db");
      connect_database(&database_path)?;
      std::env::set_current_dir(app.path().app_data_dir()?)?;

      Ok(())
    })
    .invoke_handler(tauri_handler! {
      appointment, category, customer, discount, employee,
      po_status, service_order, so_status, sale, service, service_status,
      tax_class;
      // SS-259, SS-258, SS-262: no delete, see crud_tables::no_delete.
      crud_tables::no_delete::create_assembly,
      crud_tables::no_delete::read_assembly,
      crud_tables::no_delete::read_one_assembly,
      crud_tables::no_delete::update_assembly,
      crud_tables::no_delete::create_item,
      crud_tables::no_delete::read_item,
      crud_tables::no_delete::read_one_item,
      crud_tables::no_delete::update_item,
      // SS-264: box writes refuse a new archived item inside.
      inventory::create_box,
      crud_tables::no_delete::read_item_box,
      crud_tables::no_delete::read_one_item_box,
      inventory::update_box,
      crud_tables::no_delete::create_labour,
      crud_tables::no_delete::read_labour,
      crud_tables::no_delete::read_one_labour,
      crud_tables::no_delete::update_labour,
      crud_tables::no_delete::create_vendor,
      crud_tables::no_delete::read_vendor,
      crud_tables::no_delete::read_one_vendor,
      crud_tables::no_delete::update_vendor,
      // Read only: see crud_tables::read_only.
      crud_tables::read_only::read_database_version,
      crud_tables::read_only::read_one_database_version,
      crud_tables::read_only::read_junc_assembly_item,
      crud_tables::read_only::read_one_junc_assembly_item,
      crud_tables::read_only::read_junc_service_labour,
      crud_tables::read_only::read_one_junc_service_labour,
      crud_tables::read_only::read_junc_service_item,
      crud_tables::read_only::read_one_junc_service_item,
      crud_tables::read_only::read_junc_service_assembly,
      crud_tables::read_only::read_one_junc_service_assembly,
      crud_tables::read_only::read_junc_service_order_item,
      crud_tables::read_only::read_one_junc_service_order_item,
      crud_tables::read_only::read_junc_service_order_labour,
      crud_tables::read_only::read_one_junc_service_order_labour,
      crud_tables::read_only::read_junc_service_order_assembly,
      crud_tables::read_only::read_one_junc_service_order_assembly,
      crud_tables::read_only::read_junc_service_order_service,
      crud_tables::read_only::read_one_junc_service_order_service,
      // SS-259: purchase orders and lines, written by complete_purchase_order only.
      crud_tables::read_only::read_purchase_order,
      crud_tables::read_only::read_one_purchase_order,
      crud_tables::read_only::read_junc_purchase_order_item,
      crud_tables::read_only::read_one_junc_purchase_order_item,
      crud_tables::read_only::read_junc_purchase_order_item_box,
      crud_tables::read_only::read_one_junc_purchase_order_item_box,
      // SS-259: vendor links, written by set_vendor_links only.
      crud_tables::read_only::read_junc_item_vendor,
      crud_tables::read_only::read_one_junc_item_vendor,
      crud_tables::read_only::read_junc_item_box_vendor,
      crud_tables::read_only::read_one_junc_item_box_vendor,
      complete_purchase_order::read_complete_purchase_order,
      complete_purchase_order::read_one_complete_purchase_order,
      complete_purchase_order::create_complete_purchase_order,
      complete_purchase_order::update_complete_purchase_order,
      complete_service_order::read_complete_service_order,
      complete_service_order::read_one_complete_service_order,
      complete_service_order::mark_service_order_seen,
      complete_service_order::create_complete_service_order,
      complete_service_order::update_complete_service_order,
      complete_service_order::delete_complete_service_order,
      complete_service_order::set_service_order_status,
      complete_service::read_complete_service,
      complete_service::read_one_complete_service,
      complete_service::create_complete_service,
      complete_service::update_complete_service,
      complete_service::publish_service,
      complete_service::archive_service,
      complete_service::restore_service,
      complete_service::delete_draft_service,
      complete_service::update_service_notes,
      complete_service::read_service_versions,
      complete_service::restore_service_version,
      complete_appointment::read_appointments,
      complete_appointment::mark_appointment_seen,
      complete_assembly::read_complete_assembly,
      complete_assembly::read_one_complete_assembly,
      complete_assembly::create_complete_assembly,
      complete_assembly::update_complete_assembly,
      // SS-258 kits.
      complete_assembly::build_assembly,
      complete_assembly::unbuild_assembly,
      complete_service_order::check_line_stock,
      complete_service_order::check_service_line_stock,
      inventory::read_inventory_usage,
      inventory::change_inventory_type,
      inventory::sku_in_use,
      inventory::inventory_id_by_sku,
      // SS-265: "New item…" of SO and PO pages.
      inventory::create_inventory_for_order,
      // SS-259: vendors and receiving.
      vendor_links::set_vendor_links,
      complete_purchase_order::receive_purchase_order,
      // SS-260: reorder list.
      reorder_list::read_reorder_list,
      // SS-262: tags, written by set_tags only (no generic tag commands).
      tags::read_tags,
      tags::set_tags,
      // SS-266: service order prices.
      shop_settings::read_shop_settings,
      shop_settings::update_shop_settings,
      // Plan 011: web portal connection.
      shop_settings::read_web_settings,
      shop_settings::update_web_settings,
      complete_service_order::reset_service_order_prices,
      service_order_prices::read_service_order_totals,
      // SS-264: archive, restore, delete; reads without archived records.
      archive::archive_inventory,
      archive::restore_inventory,
      archive::delete_inventory,
      archive::read_active_item,
      archive::read_active_item_box,
      archive::read_active_labour,
      archive::read_active_assembly,
      archive::read_active_complete_assembly,
      backend::save_file::save_text_file,
      backend::print::print_window,
      backend::account::read_password_requirements,
      backend::account::create_account,
      backend::account::login,
      web_portal_commands::test_web_connection,
      web_portal_commands::sync_web,
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
