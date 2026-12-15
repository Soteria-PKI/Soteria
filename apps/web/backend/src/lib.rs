//! The web backend of Soteria.
//!
//! The desktop app sends appointment requests to it (see
//! [`routes::DesktopRoutes`]), and staff approve or reject them from the web
//! portal (see [`routes::AppointmentRoutes`]). Everything is stored in
//! PostgreSQL, using the migrations in `migrations/`.

pub mod app_state;
pub mod appointments;
pub mod auth;
pub mod config;
pub mod customers;
pub mod error;
pub mod routes;
pub mod services;
pub mod staff;

#[cfg(test)]
mod test_support;
