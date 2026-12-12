use sqlx::PgPool;

use super::{NewService, Service, ServiceUpdate};
use crate::error::ApiError;

/// The longest a service can last: one day.
pub const MAX_DURATION_MINUTES: i32 = 24 * 60;

/// Manages the services customers can book: the desktop app lists the active
/// ones, and administrators add and change them.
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
    let services = sqlx::query_as(
      "SELECT id, name, description, duration_minutes, is_active FROM service \
       WHERE is_active OR $1 ORDER BY name",
    )
    .bind(are_inactive_included)
    .fetch_all(&self.pool)
    .await?;

    Ok(services)
  }

  /// Adds a service, active from the start.
  ///
  /// # Errors
  ///
  /// [`ApiError::Validation`] when the name is empty or the duration isn't
  /// between 1 and [`MAX_DURATION_MINUTES`].
  pub async fn create(&self, new_service: &NewService) -> Result<Service, ApiError> {
    let name = Self::checked_name(&new_service.name)?;
    Self::check_duration(new_service.duration_minutes)?;

    let description = Self::cleaned_description(new_service.description.as_deref());
    let service = sqlx::query_as(
      "INSERT INTO service (name, description, duration_minutes) VALUES ($1, $2, $3) \
       RETURNING id, name, description, duration_minutes, is_active",
    )
    .bind(name)
    .bind(description)
    .bind(new_service.duration_minutes)
    .fetch_one(&self.pool)
    .await?;

    Ok(service)
  }

  /// Changes the fields given in `update`, leaving the others as they are.
  ///
  /// # Errors
  ///
  /// - [`ApiError::Validation`], as for [`ServiceCatalogue::create`].
  /// - [`ApiError::NotFound`] when no service has this id.
  pub async fn update(&self, service_id: i64, update: &ServiceUpdate) -> Result<Service, ApiError> {
    let name = match &update.name {
      Some(name) => Some(Self::checked_name(name)?),
      None => None,
    };
    if let Some(duration_minutes) = update.duration_minutes {
      Self::check_duration(duration_minutes)?;
    }

    let is_description_updated = update.description.is_some();
    let description = Self::cleaned_description(update.description.as_deref());
    sqlx::query_as(
      "UPDATE service SET \
         name = COALESCE($2, name), \
         description = CASE WHEN $3 THEN $4 ELSE description END, \
         duration_minutes = COALESCE($5, duration_minutes), \
         is_active = COALESCE($6, is_active) \
       WHERE id = $1 \
       RETURNING id, name, description, duration_minutes, is_active",
    )
    .bind(service_id)
    .bind(name)
    .bind(is_description_updated)
    .bind(description)
    .bind(update.duration_minutes)
    .bind(update.is_active)
    .fetch_optional(&self.pool)
    .await?
    .ok_or(ApiError::NotFound("service"))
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
  async fn updates_only_the_given_fields(pool: PgPool) {
    let catalogue = ServiceCatalogue::new(pool.clone());
    let service_id = TestData::new(pool).service(60, true).await;
    let update = ServiceUpdate {
      duration_minutes: Some(90),
      description: Some("  ".to_string()),
      ..Default::default()
    };

    let service = catalogue.update(service_id, &update).await.unwrap();

    assert_eq!(service.duration_minutes, 90);
    assert_eq!(service.description, None);
    assert_eq!(service.name, TestData::SERVICE_NAME);
  }

  #[sqlx::test]
  async fn refuses_invalid_durations(pool: PgPool) {
    let catalogue = ServiceCatalogue::new(pool);
    let new_service = NewService {
      name: "Inspection".to_string(),
      description: None,
      duration_minutes: 0,
    };

    let result = catalogue.create(&new_service).await;

    assert!(matches!(result, Err(ApiError::Validation(_))));
  }
}
