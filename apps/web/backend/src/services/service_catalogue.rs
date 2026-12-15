use sqlx::PgPool;

use super::{DesktopService, Service};
use crate::error::ApiError;

/// The longest a service can last: one day.
pub const MAX_DURATION_MINUTES: i32 = 24 * 60;

/// Manages the services customers can book: the desktop app sends them, and
/// administrators show or hide them on the booking page.
#[derive(Debug, Clone)]
pub struct ServiceCatalogue {
  pool: PgPool,
}

impl ServiceCatalogue {
  pub fn new(pool: PgPool) -> Self {
    Self { pool }
  }

  /// Lists the services by name, including the inactive ones only when
  /// `are_inactive_included`.
  ///
  /// # Errors
  ///
  /// [`ApiError::Database`] when the query fails.
  pub async fn list(&self, are_inactive_included: bool) -> Result<Vec<Service>, ApiError> {
    // price::float8: sqlx reads NUMERIC only with a decimal crate; f64 is enough for
    // a price shown on a page.
    let services = sqlx::query_as(
      "SELECT id, name, description, duration_minutes, is_active, \
         price::float8 AS price, category_name, version_number \
       FROM service \
       WHERE is_active OR $1 ORDER BY name",
    )
    .bind(are_inactive_included)
    .fetch_all(&self.pool)
    .await?;

    Ok(services)
  }

  /// Shows the service on the booking page when `is_active`, hides it
  /// otherwise.
  ///
  /// # Errors
  ///
  /// [`ApiError::NotFound`] when no service has this id.
  pub async fn set_availability(&self, service_id: i64, is_active: bool) -> Result<(), ApiError> {
    let result = sqlx::query("UPDATE service SET is_active = $2 WHERE id = $1")
      .bind(service_id)
      .bind(is_active)
      .execute(&self.pool)
      .await?;
    if result.rows_affected() == 0 {
      return Err(ApiError::NotFound("service"));
    }

    Ok(())
  }

  /// Adds or changes the service the desktop app knows as
  /// `desktop_service_id`. An unpublished service is hidden from booking. A
  /// new service is shown at once; a known one stays hidden when it was
  /// hidden, by staff or by an earlier unpublish.
  ///
  /// # Errors
  ///
  /// [`ApiError::Validation`] when the name is empty, the duration isn't
  /// between 1 and [`MAX_DURATION_MINUTES`] or the price is negative.
  pub async fn save_from_desktop(
    &self,
    desktop_service_id: i64,
    desktop_service: &DesktopService,
  ) -> Result<(), ApiError> {
    let name = Self::checked_name(&desktop_service.name)?;
    Self::check_duration(desktop_service.duration_minutes)?;
    if desktop_service.price < 0.0 {
      return Err(ApiError::Validation(
        "The price can't be negative.".to_string(),
      ));
    }

    let description = Self::cleaned_description(desktop_service.description.as_deref());
    let category_name = Self::cleaned_description(desktop_service.category_name.as_deref());
    let update_result = sqlx::query(
      "UPDATE service SET \
         name = $2, description = $3, category_name = $4, duration_minutes = $5, \
         price = $6, desktop_version_id = $7, version_number = $8, \
         is_active = is_active AND $9 \
       WHERE desktop_service_id = $1",
    )
    .bind(desktop_service_id)
    .bind(name)
    .bind(&description)
    .bind(&category_name)
    .bind(desktop_service.duration_minutes)
    .bind(desktop_service.price)
    .bind(desktop_service.desktop_version_id)
    .bind(desktop_service.version_number)
    .bind(desktop_service.published)
    .execute(&self.pool)
    .await?;
    if update_result.rows_affected() > 0 {
      return Ok(());
    }

    sqlx::query(
      "INSERT INTO service \
         (desktop_service_id, name, description, category_name, duration_minutes, \
          price, desktop_version_id, version_number, is_active) \
       VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(desktop_service_id)
    .bind(name)
    .bind(description)
    .bind(category_name)
    .bind(desktop_service.duration_minutes)
    .bind(desktop_service.price)
    .bind(desktop_service.desktop_version_id)
    .bind(desktop_service.version_number)
    .bind(desktop_service.published)
    .execute(&self.pool)
    .await?;

    Ok(())
  }

  /// Returns the name trimmed.
  ///
  /// # Errors
  ///
  /// [`ApiError::Validation`] when nothing is left of it.
  fn checked_name(name: &str) -> Result<&str, ApiError> {
    let name = name.trim();
    if name.is_empty() {
      return Err(ApiError::Validation(
        "The service's name can't be empty.".to_string(),
      ));
    }

    Ok(name)
  }

  /// # Errors
  ///
  /// [`ApiError::Validation`] when the duration isn't between 1 and
  /// [`MAX_DURATION_MINUTES`].
  fn check_duration(duration_minutes: i32) -> Result<(), ApiError> {
    if !(1..=MAX_DURATION_MINUTES).contains(&duration_minutes) {
      return Err(ApiError::Validation(format!(
        "The duration must be between 1 and {MAX_DURATION_MINUTES} minutes."
      )));
    }

    Ok(())
  }

  /// Returns the description trimmed, or `None` when there isn't one or
  /// nothing is left of it.
  fn cleaned_description(description: Option<&str>) -> Option<String> {
    description
      .map(str::trim)
      .filter(|description| !description.is_empty())
      .map(str::to_string)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::test_support::TestData;

  #[sqlx::test]
  async fn lists_inactive_services_only_when_asked(pool: PgPool) {
    let catalogue = ServiceCatalogue::new(pool.clone());
    let test_data = TestData::new(pool);
    let active_service_id = test_data.service(60, true).await;
    test_data.service(60, false).await;

    let active_services = catalogue.list(false).await.unwrap();
    let all_services = catalogue.list(true).await.unwrap();

    assert_eq!(active_services.len(), 1);
    assert_eq!(active_services[0].id, active_service_id);
    assert_eq!(all_services.len(), 2);
  }

  #[sqlx::test]
  async fn refuses_invalid_durations(pool: PgPool) {
    let catalogue = ServiceCatalogue::new(pool);
    let desktop_service = DesktopService {
      name: "Inspection".to_string(),
      description: None,
      category_name: None,
      duration_minutes: 0,
      price: 50.0,
      desktop_version_id: 1,
      version_number: 1,
      published: true,
    };

    let result = catalogue.save_from_desktop(1, &desktop_service).await;

    assert!(matches!(result, Err(ApiError::Validation(_))));
  }
}
