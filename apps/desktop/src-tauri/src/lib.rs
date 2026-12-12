pub mod backend;
pub use backend::db::{
  database_connection::connect_database,
  tables::{complete_service_order, crud_tables},
};
use backend::web_portal::{WebPortalClient, web_portal_commands};
use std::fs;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .manage(WebPortalClient::from_build_env())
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
      appointment, assembly, category, customer, discount, employee, item, item_box,
      labour, purchase_order, service_order, so_status, sale, service, tag, tax_class, vendor;
      complete_service_order::read_complete_service_order,
      complete_service_order::read_one_complete_service_order,
      complete_service_order::create_complete_service_order,
      complete_service_order::update_complete_service_order,
      complete_service_order::delete_complete_service_order,
      complete_service_order::set_service_order_status,
      backend::account::read_password_requirements,
      backend::account::create_account,
      backend::account::login,
      web_portal_commands::list_portal_services,
      web_portal_commands::request_portal_appointment,
      web_portal_commands::read_portal_appointment_status,
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
