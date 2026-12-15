//! The web backend of Soteria.
//!
//! Customers request appointments on its public pages (see
//! [`routes::PublicRoutes`]), staff approve or reject them from the web portal
//! (see [`routes::AppointmentRoutes`]) and the desktop app sends its services
//! and copies decided appointments (see [`routes::DesktopRoutes`]). Everything
//! is stored in PostgreSQL, using the migrations in `migrations/`.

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
